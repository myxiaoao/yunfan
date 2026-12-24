//! The one kernel the app runs.

use crate::settings;
use anyhow::{Context, bail};
use core_lib::api::{Api, Connection, Group, Monitor, Snapshot, node_behind, path};
use core_lib::config::{self, Skipped};
use core_lib::delay::{self, TestEntry};
use core_lib::process::{Process, new_addresses, stop_leftover};
use core_lib::subscription::Store;
use core_lib::{health, lookup, rules};
use serde_json::{Value, json};
use std::collections::{HashMap, VecDeque};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};

const START_TIMEOUT: Duration = Duration::from_secs(30);
pub const CONFIG_FILE: &str = "config.json";
pub const TEMPLATE_FILE: &str = "template.json";
pub const STORE_FILE: &str = "subscriptions.json";
/// Ended connections that are kept.
const MAX_CLOSED: usize = 500;

struct Running {
    process: Process,
    api: Api,
    test: TestEntry,
    /// Once it is ready.
    monitor: Option<Monitor>,
}

static KERNEL: Mutex<Option<Running>> = Mutex::new(None);
/// Held while the config is written and put to use, which happens one at a time.
static CONFIG: Mutex<()> = Mutex::new(());
/// The nodes the kernel refused in the last config.
static SKIPPED: Mutex<Vec<Skipped>> = Mutex::new(vec![]);

/// The nodes of the last config, in its order, which delay tests know them by.
static NODES: Mutex<Vec<String>> = Mutex::new(vec![]);
/// The last delay of each tested node; `None` for one that did not answer.
static DELAYS: LazyLock<Mutex<HashMap<String, Option<u32>>>> = LazyLock::new(Mutex::default);

/// Connections that ended, newest first, with when they did.
static CLOSED: Mutex<VecDeque<(Connection, SystemTime)>> = Mutex::new(VecDeque::new());

pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn kernel() -> MutexGuard<'static, Option<Running>> {
    lock(&KERNEL)
}

pub fn skipped() -> Vec<Skipped> {
    lock(&SKIPPED).clone()
}

/// The running kernel's API, for calls that should not hold the lock.
pub fn api() -> anyhow::Result<Api> {
    kernel().as_ref().map(|r| r.api.clone()).context("内核未运行")
}

/// Puts a renamed subscription to use. Its nodes get new tags, by which the kernel remembers what
/// each group uses, so the choices are made again.
pub fn apply_renamed(dir: &Path, old: &str, new: &str) -> anyhow::Result<()> {
    let (old, new) = (config::tag_prefix(old), config::tag_prefix(new));
    let groups = api().and_then(|a| a.groups()).unwrap_or_default();
    apply(dir)?;
    for group in groups.iter().filter(|g| g.selectable) {
        if let Some(node) = group.now.strip_prefix(&old) {
            api()?.select(&group.name, &format!("{new}{node}"))?;
        }
    }
    Ok(())
}

/// Checks and uses a changed template. The caller restores the old one after an error.
pub fn apply_template(dir: &Path) -> anyhow::Result<()> {
    if api().is_ok() {
        return apply(dir);
    }
    let _config = lock(&CONFIG);
    let (api, test) = new_addresses()?;
    write_config(dir, &api, &test)
}

/// `Err` when no kernel runs any more. `None` when it cannot be read now.
pub fn poll(dir: &Path) -> Result<Option<Snapshot>, String> {
    let _ = core_lib::log::trim(dir);
    let mut guard = kernel();
    let Some(running) = guard.as_mut() else { return Err("内核已停止".into()) };
    if let Some(reason) = running.process.exited() {
        *guard = None;
        return Err(reason);
    }
    let snapshot = running.monitor.as_mut().and_then(|m| m.poll().ok());
    if let Some(snapshot) = &snapshot {
        let mut closed = lock(&CLOSED);
        for connection in &snapshot.ended {
            closed
                .push_front((Connection { upload_rate: 0, download_rate: 0, ..connection.clone() }, SystemTime::now()));
        }
        closed.truncate(MAX_CLOSED);
    }
    Ok(snapshot)
}

pub fn closed() -> Vec<(Connection, SystemTime)> {
    lock(&CLOSED).iter().cloned().collect()
}

pub fn clear_closed() {
    lock(&CLOSED).clear();
}

pub fn start(dir: &Path) -> anyhow::Result<()> {
    let _config = lock(&CONFIG);
    std::fs::create_dir_all(dir)?;
    if settings::load(dir)?.tun && !settings::is_authorized(dir) {
        bail!("TUN 需要先在设置中授权内核");
    }
    stop_leftover(&binary(dir), dir)?;
    let (api, test) = new_addresses()?;
    write_config(dir, &api, &test)?;
    let process = Process::spawn(&binary(dir), &dir.join(CONFIG_FILE), dir)?;
    // Kept before it is ready, so quitting meanwhile stops it.
    *kernel() = Some(Running { process, api: api.clone(), test, monitor: None });
    wait_until_ready(api)
}

/// Puts changed subscriptions to use. A config that comes out the same leaves the kernel, and with
/// it the open connections, alone.
pub fn apply(dir: &Path) -> anyhow::Result<()> {
    let _config = lock(&CONFIG);
    let Some((api, test)) = kernel().as_ref().map(|r| (r.api.clone(), r.test.clone())) else { return Ok(()) };
    let before = std::fs::read(dir.join(CONFIG_FILE))?;
    write_config(dir, &api, &test)?;
    if std::fs::read(dir.join(CONFIG_FILE))? == before {
        return Ok(());
    }
    if let Some(running) = kernel().as_mut() {
        running.monitor = None;
        running.process.reload();
    }
    // The old API answers until the kernel takes the signal.
    std::thread::sleep(Duration::from_millis(300));
    wait_until_ready(api)
}

fn write_config(dir: &Path, api: &Api, test: &TestEntry) -> anyhow::Result<()> {
    let store = Store::load(&dir.join(STORE_FILE))?;
    let template = template(dir, api)?;
    let config = dir.join(CONFIG_FILE);
    let (built, skipped) =
        core_lib::kernel::write_config(&binary(dir), &template, &store.subscriptions, Some(test), &config)?;
    *lock(&SKIPPED) = skipped;
    *lock(&NODES) = built.nodes;
    Ok(())
}

fn wait_until_ready(api: Api) -> anyhow::Result<()> {
    let deadline = Instant::now() + START_TIMEOUT;
    loop {
        let ready = api.is_ready();
        let mut guard = kernel();
        let Some(running) = guard.as_mut() else { bail!("已停止") };
        if let Some(reason) = running.process.exited() {
            *guard = None;
            bail!(reason);
        }
        if ready {
            running.monitor = Some(Monitor::new(api));
            return Ok(());
        }
        if Instant::now() > deadline {
            *guard = None;
            bail!("内核启动超时");
        }
        drop(guard);
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Tests the nodes behind the members of a group, or every node. Results show as they come.
pub fn test(group: Option<&str>) -> anyhow::Result<()> {
    let entry = kernel().as_ref().map(|r| r.test.clone()).context("内核未运行")?;
    let nodes = lock(&NODES).clone();
    let wanted: Vec<usize> = match group {
        None => (0..nodes.len()).collect(),
        Some(name) => {
            let groups = api()?.groups()?;
            let group = groups.iter().find(|g| g.name == name).context("没有这个策略组")?;
            let behind: Vec<&str> = group.members.iter().map(|m| node_behind(&groups, m)).collect();
            (0..nodes.len()).filter(|i| behind.contains(&nodes[*i].as_str())).collect()
        }
    };
    delay::measure_all(&entry, &wanted, |i, delay| {
        lock(&DELAYS).insert(nodes[i].clone(), delay);
    });
    Ok(())
}

/// Tests the nodes the rules lead to by the user's choice. Gives those that do not answer, or
/// `None` when that says nothing because the network itself is down.
pub fn failing_nodes(dir: &Path) -> anyhow::Result<Option<Vec<String>>> {
    let entry = kernel().as_ref().map(|r| r.test.clone()).context("内核未运行")?;
    let nodes = lock(&NODES).clone();
    let (groups, targets) = (api()?.groups()?, targets(dir)?);
    let used = health::in_use(&groups, &targets);
    let wanted: Vec<usize> = (0..nodes.len()).filter(|i| used.contains(&nodes[*i].as_str())).collect();
    let failing = Mutex::new(vec![]);
    delay::measure_all(&entry, &wanted, |i, delay| {
        lock(&DELAYS).insert(nodes[i].clone(), delay);
        if delay.is_none() {
            lock(&failing).push(nodes[i].clone());
        }
    });
    let failing = std::mem::take(&mut *lock(&failing));
    // The direct way comes after the nodes in the config.
    Ok((failing.is_empty() || delay::is_online(&entry, nodes.len())).then_some(failing))
}

/// The automatic groups that can take over from a node.
pub fn substitutes(dir: &Path, node: &str) -> anyhow::Result<Vec<(String, String)>> {
    Ok(health::rescue(&api()?.groups()?, &targets(dir)?, node))
}

/// Gives the groups that use `node` over to an automatic one.
pub fn leave(dir: &Path, node: &str) -> anyhow::Result<()> {
    let api = api()?;
    for (group, automatic) in substitutes(dir, node)? {
        // Its last test may be from before the node failed.
        api.retest(&automatic)?;
        if node_behind(&api.groups()?, &automatic) == node {
            bail!("{automatic} 中没有其他可用的节点");
        }
        api.select(&group, &automatic)?;
    }
    Ok(())
}

/// Where the rules send traffic.
fn targets(dir: &Path) -> anyhow::Result<Vec<String>> {
    Ok(rules::list(&load_template(dir)?).into_iter().map(|r| r.target).collect())
}

/// The rule an address meets, and the way from its target to a node.
pub fn lookup(dir: &Path, text: &str) -> anyhow::Result<(String, Vec<String>)> {
    let api = api()?;
    let config = serde_json::from_slice(&std::fs::read(dir.join(CONFIG_FILE))?)?;
    let found = lookup::find(&api, &config, port(dir)?, text)?;
    let groups = api.groups()?;
    let way = path(&groups, &found.target).into_iter().map(str::to_owned).collect();
    Ok((found.condition, way))
}

/// The last delay of the node behind a member: 0 when it did not answer, `None` when not tested.
pub fn delay_of(groups: &[Group], member: &str) -> Option<u32> {
    lock(&DELAYS).get(node_behind(groups, member)).map(|d| d.unwrap_or(0))
}

/// Ends what an earlier run of the app left behind.
pub fn clean_up(dir: &Path) -> anyhow::Result<()> {
    let _config = lock(&CONFIG);
    if kernel().is_none() { stop_leftover(&binary(dir), dir) } else { Ok(()) }
}

/// The port programs connect to, from the template's `mixed` inbound.
pub fn port(dir: &Path) -> anyhow::Result<u16> {
    let template = load_template(dir)?;
    let mixed = template["inbounds"].as_array().into_iter().flatten().find(|i| i["type"] == "mixed");
    let port = mixed.and_then(|i| i["listen_port"].as_u64()).and_then(|p| p.try_into().ok());
    port.context("模板中没有 mixed 入站")
}

pub fn binary(dir: &Path) -> PathBuf {
    std::env::var_os("SING_BOX").map_or_else(|| dir.join("sing-box"), PathBuf::from)
}

pub fn stop() {
    let running = kernel().take();
    drop(running);
}

/// For quitting, which waits 200 ms at most: signals without waiting for the end.
pub fn terminate() {
    if let Some(running) = kernel().as_ref() {
        running.process.terminate();
    }
}

/// The user's `template.json`, or a plain one that sends everything through one group.
pub fn load_template(dir: &Path) -> anyhow::Result<Value> {
    Ok(match std::fs::read(dir.join(TEMPLATE_FILE)) {
        Ok(bytes) => serde_json::from_slice(&bytes).context("template.json 格式错误")?,
        Err(e) if e.kind() == ErrorKind::NotFound => serde_json::from_str(include_str!("template.json"))?,
        Err(e) => return Err(e).context("无法读取 template.json"),
    })
}

fn template(dir: &Path, api: &Api) -> anyhow::Result<Value> {
    let mut template = load_template(dir)?;
    // The log page needs the times, and what each connection matched.
    template["log"] = json!({ "level": "info", "timestamp": true });
    core_lib::rules::add_modes(&mut template)?;
    if !settings::load(dir)?.tun {
        config::remove_tun(&mut template);
    }
    template["experimental"] = json!({
        "clash_api": { "external_controller": format!("127.0.0.1:{}", api.port), "secret": api.secret },
        "cache_file": { "enabled": true, "path": "cache.db", "store_fakeip": true },
    });
    Ok(template)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs the mock kernel: start, read connections, end by itself, start again, stop.
    #[test]
    fn from_start_to_stop() {
        let dir = tempfile::tempdir().unwrap();
        // SAFETY: the only test of this binary that runs without being asked for.
        unsafe { std::env::set_var("SING_BOX", concat!(env!("CARGO_MANIFEST_DIR"), "/tests/mock-kernel.py")) };
        assert!(poll(dir.path()).is_err());
        start(dir.path()).unwrap();
        assert_eq!(poll(dir.path()).unwrap().unwrap().connections.len(), 3);

        // Only a changed config reaches the kernel.
        let reloads = || std::fs::read_to_string(dir.path().join("reloads")).unwrap_or_default().len();
        apply(dir.path()).unwrap();
        assert_eq!(reloads(), 0);
        let mut store = Store::default();
        store.add("A", "https://a.example").unwrap().nodes =
            core_lib::parse::parse("trojan://p@a.example:443#n").unwrap();
        store.save(&dir.path().join(STORE_FILE)).unwrap();
        apply(dir.path()).unwrap();
        assert_eq!(reloads(), 1);

        // A change keeps a backup, and going back to that one keeps another.
        let target = || rules::list(&load_template(dir.path()).unwrap()).pop().unwrap().target;
        crate::rules::change(dir.path(), |t| rules::set_target(t, "final", "DIRECT")).unwrap();
        assert_eq!((target().as_str(), reloads()), ("DIRECT", 2));
        let entry = &core_lib::backup::list(dir.path())[0];
        assert_eq!(entry.subscriptions, 1);
        let mut backup = core_lib::backup::load(dir.path(), entry.time).unwrap();
        crate::rules::restore(dir.path(), &backup).unwrap();
        assert_eq!((target().as_str(), reloads()), ("PROXY", 3));
        assert_eq!(core_lib::backup::list(dir.path()).len(), 2);
        // One that does not work changes nothing.
        backup.template["outbounds"] = json!([{ "tag": "X", "type": "selector", "nodes": { "filter": "(" } }]);
        backup.subscriptions.clear();
        assert!(crate::rules::restore(dir.path(), &backup).is_err());
        assert_eq!(target(), "PROXY");
        assert_eq!(crate::subscriptions::load(dir.path()).unwrap().len(), 1);

        let groups = api().unwrap().groups().unwrap();
        assert_eq!((groups[0].name.as_str(), groups[0].now.as_str()), ("PROXY", "DIRECT"));
        api().unwrap().select("PROXY", "A / n").unwrap();
        let groups = api().unwrap().groups().unwrap();
        assert_eq!(groups[0].now, "A / n");
        assert_eq!(delay_of(&groups, "A / n"), None);
        assert_eq!(api().unwrap().mode().unwrap(), "rule");
        api().unwrap().set_mode("global").unwrap();
        assert_eq!(api().unwrap().mode().unwrap(), "global");

        let id = store.subscriptions[0].id.clone();
        store.edit(&id, "B", None).unwrap();
        store.save(&dir.path().join(STORE_FILE)).unwrap();
        apply_renamed(dir.path(), "A", "B").unwrap();
        assert_eq!(api().unwrap().groups().unwrap()[0].now, "B / n");
        store.edit(&id, "A", None).unwrap();
        store.save(&dir.path().join(STORE_FILE)).unwrap();
        apply_renamed(dir.path(), "B", "A").unwrap();

        // The mock has no inbounds: the node does not answer, and DIRECT is no node.
        test(Some("PROXY")).unwrap();
        assert_eq!(delay_of(&groups, "A / n"), Some(0));
        assert_eq!(delay_of(&groups, "PROXY"), Some(0));
        assert_eq!(delay_of(&groups, "DIRECT"), None);

        terminate();
        let deadline = Instant::now() + Duration::from_secs(5);
        while poll(dir.path()).is_ok() {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(20));
        }
        start(dir.path()).unwrap();
        stop();
        assert!(poll(dir.path()).is_err());
    }

    /// Needs the kernel and a network: `SING_BOX=/path/to/sing-box cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn leaves_a_dead_node() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::default();
        let nodes = "trojan://p@127.0.0.1:1#dead";
        store.add("A", "https://a.example").unwrap().nodes = core_lib::parse::parse(nodes).unwrap();
        store.save(&dir.path().join(STORE_FILE)).unwrap();
        let mut template = load_template(dir.path()).unwrap();
        template["inbounds"] = json!([]);
        template["outbounds"] = json!([
            { "type": "direct", "tag": "DIRECT" },
            { "type": "selector", "tag": "NODE", "nodes": {} },
            { "type": "selector", "tag": "PROXY", "outbounds": ["NODE", "AUTO"] },
            { "type": "urltest", "tag": "AUTO", "outbounds": ["DIRECT"], "nodes": {} },
        ]);
        std::fs::write(dir.path().join(TEMPLATE_FILE), template.to_string()).unwrap();

        start(dir.path()).unwrap();
        assert_eq!(failing_nodes(dir.path()).unwrap(), Some(vec!["A / dead".to_owned()]));
        assert_eq!(substitutes(dir.path(), "A / dead").unwrap(), [("PROXY".to_owned(), "AUTO".to_owned())]);
        leave(dir.path(), "A / dead").unwrap();
        let groups = api().unwrap().groups().unwrap();
        assert_eq!(node_behind(&groups, "PROXY"), "DIRECT");
        assert_eq!(failing_nodes(dir.path()).unwrap(), Some(vec![]));
        stop();
    }
}
