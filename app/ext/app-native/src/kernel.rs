//! The one kernel the app runs.

use crate::{devices, gateway, journal, networks, records, relays, services, settings, speed};
use anyhow::{Context, bail};
use core_lib::api::{Api, Connection, Group, Monitor, Snapshot, is_new_connection, node_behind, path};
use core_lib::config::{self, Skipped};
use core_lib::delay::{self, Quality, TestEntry};
use core_lib::destination::Destination;
use core_lib::groups::{self, Choice};
use core_lib::hits::Follower;
use core_lib::lan::Share;
use core_lib::log::Search;
use core_lib::process::{Memory, Process, holder_of, memory_of, new_addresses, stop_leftover};
use core_lib::slots::{self, Slots};
use core_lib::subscription::{Store, now, write_private};
use core_lib::tr;
use core_lib::visit::{self, Problem};
use core_lib::{health, lan, lookup, options, ports, rule_groups, rule_sets, rules, sleep, system_dns};
use serde_json::{Value, json};
use std::collections::{HashMap, VecDeque};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::ErrorKind;
use std::net::{IpAddr, Ipv4Addr, TcpListener};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};

const START_TIMEOUT: Duration = Duration::from_secs(30);
/// A kernel that answers and has not said what came of a new config by then is taken to have it.
const SILENCE: Duration = Duration::from_secs(5);
/// How soon rules that ended are taken out again when that failed, in seconds.
const EXPIRE_AGAIN: u64 = 60;
pub const CONFIG_FILE: &str = "config.json";
pub const TEMPLATE_FILE: &str = "template.json";
pub const STORE_FILE: &str = "subscriptions.json";
/// What the kernel remembers: the members the user chose, and its answers for names.
const CACHE_FILE: &str = "cache.db";
/// Ended connections that are kept.
const MAX_CLOSED: usize = 500;
const MAX_BLOCKED: usize = 200;
/// How long an address stays before it is the one of a new network.
const SETTLED: Duration = Duration::from_secs(5);
/// A shorter sleep leaves the connections alone: they may well outlive it.
const LONG_SLEEP: Duration = Duration::from_secs(60);

struct Running {
    /// Tells it from those before and after.
    id: u64,
    process: Process,
    api: Api,
    test: TestEntry,
    /// Once it is ready.
    monitor: Option<Monitor>,
    /// All the computer's sleep, as of the last look.
    slept: Duration,
}

impl Running {
    /// Lets go of the connections a long sleep has ended. On macOS the kernel does not see that it
    /// slept, and would wait for answers on the one to its DNS server until they time out.
    fn wake(&mut self, slept: Duration) {
        let is_fresh = slept.saturating_sub(self.slept) < LONG_SLEEP;
        // Closing all also makes the kernel reset its network. When that fails the next look tries again.
        if is_fresh || self.api.close(None).is_ok() {
            if !is_fresh {
                let time = (slept - self.slept).as_secs();
                journal::info(&core_lib::journal::woke(time));
            }
            self.slept = slept;
        }
    }
}

static KERNEL: Mutex<Option<Running>> = Mutex::new(None);
/// Whether the user wants one, also while an update or another config has none run for a moment.
static WANTED: AtomicBool = AtomicBool::new(false);
/// How many changes go on that may leave no kernel for a moment, which is no crash.
static CHANGING: AtomicUsize = AtomicUsize::new(0);
/// Held while the config is written and put to use, which happens one at a time.
static CONFIG: Mutex<()> = Mutex::new(());

/// The nodes of a config in its order, which delay tests know them by.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Nodes {
    names: Vec<String>,
    /// What they are: one can have the name and the place of another.
    print: u64,
}

impl Nodes {
    fn of(built: core_lib::config::Built) -> Self {
        let mut print = DefaultHasher::new();
        let outbounds = built.config["outbounds"].as_array().into_iter().flatten();
        outbounds.take(built.nodes.len()).for_each(|o| o.to_string().hash(&mut print));
        Self { names: built.nodes, print: print.finish() }
    }
}

impl std::ops::Deref for Nodes {
    type Target = Vec<String>;

    fn deref(&self) -> &Vec<String> {
        &self.names
    }
}

/// What there is to know of a config. All of it changes at once, when the kernel has taken the config.
#[derive(Default)]
struct Active {
    nodes: Nodes,
    /// Those the kernel refused.
    skipped: Vec<Skipped>,
    /// The rules, which the kernel's log names by their index, and what is behind each.
    rules: Vec<Value>,
    slots: Slots,
    /// Where it sends what no rule takes, and everything in global mode.
    main: (String, String),
    /// The policy groups as the template makes them.
    policies: Vec<groups::Group>,
    /// The ports with a way of their own.
    ports: Vec<ports::Port>,
    /// The DNS server of the local network, when that is to have one.
    router: Option<Option<IpAddr>>,
    /// The addresses other devices reach the kernel at, when they may.
    shared: Option<Vec<Ipv4Addr>>,
}

static ACTIVE: LazyLock<Mutex<Arc<Active>>> = LazyLock::new(Mutex::default);

/// The nodes the user chose that are gone.
static LOST: Mutex<Vec<Lost>> = Mutex::new(vec![]);

/// Other addresses this Mac has now than those it shares, and since when.
static MOVED: Mutex<Option<(Vec<Ipv4Addr>, Instant)>> = Mutex::new(None);
/// Whether a thread puts those to use.
static MOVING: AtomicBool = AtomicBool::new(false);

/// When logs that are too old were taken out last.
static TIDIED: Mutex<Option<Instant>> = Mutex::new(None);
const TIDY_EVERY: Duration = Duration::from_secs(6 * 60 * 60);

/// When the next rule ends.
static NEXT_END: Mutex<Option<u64>> = Mutex::new(None);

/// The last delay of each tested node; `None` for one that did not answer.
static DELAYS: LazyLock<Mutex<HashMap<String, Option<u32>>>> = LazyLock::new(Mutex::default);

/// What the last tests of each node gave, oldest first; 0 when it did not answer.
static HISTORY: LazyLock<Mutex<HashMap<String, VecDeque<u32>>>> = LazyLock::new(Mutex::default);
const MAX_HISTORY: usize = 12;

/// When data last came from each node.
static HEARD: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Mutex::default);
/// Whether there was a new connection since the last look at the nodes in use.
static BUSY: AtomicBool = AtomicBool::new(true);
/// The nodes that did not answer in that look.
static SILENT: Mutex<Vec<String>> = Mutex::new(vec![]);
/// Those the log says have failed, with since when, until a test has an answer again.
static DOWN: LazyLock<Mutex<HashMap<String, SystemTime>>> = LazyLock::new(Mutex::default);

/// Connections that ended, newest first, with when they did.
static CLOSED: Mutex<VecDeque<(Connection, SystemTime)>> = Mutex::new(VecDeque::new());
/// Those a rule refused.
static BLOCKED: Mutex<VecDeque<(Connection, SystemTime)>> = Mutex::new(VecDeque::new());

pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn kernel() -> MutexGuard<'static, Option<Running>> {
    lock(&KERNEL)
}

fn active() -> Arc<Active> {
    lock(&ACTIVE).clone()
}

pub fn skipped() -> Vec<Skipped> {
    active().skipped.clone()
}

/// Whether the kernel still knows these nodes by their places here. What was found out by place says
/// nothing of a node once another config is in use.
pub fn is_current(nodes: &Nodes) -> bool {
    CHANGING.load(Ordering::Relaxed) == 0 && active().nodes == *nodes
}

/// The running kernel's API, for calls that should not hold the lock.
pub fn api() -> anyhow::Result<Api> {
    kernel().as_ref().map(|r| r.api.clone()).context(tr!("内核未运行", "The kernel is not running"))
}

/// The groups. The user has nothing to choose in one that goes by speed, though the kernel would let them.
pub fn groups() -> anyhow::Result<Vec<Group>> {
    let mut groups = api()?.groups()?;
    groups.iter_mut().for_each(|g| g.selectable &= !is_by_speed(&g.name));
    Ok(groups)
}

pub fn has_by_speed() -> bool {
    active().policies.iter().any(|g| g.choice == Choice::Speed)
}

pub fn is_by_speed(group: &str) -> bool {
    active().policies.iter().any(|g| g.name == group && g.choice == Choice::Speed)
}

/// Whether the traffic of a group never goes directly.
pub fn is_locked(group: &str) -> bool {
    active().policies.iter().any(|g| g.name == group && g.locked)
}

/// The last tests of the nodes that are in use now, by their tags.
pub fn history() -> Vec<(String, Vec<u32>)> {
    let nodes = active().nodes.clone();
    let mut history = lock(&HISTORY);
    history.retain(|node, _| nodes.iter().any(|n| n == node));
    history.iter().map(|(node, all)| (node.clone(), all.iter().copied().collect())).collect()
}

/// Whether a group is made to hold nodes, though none may fit it now.
pub fn takes_nodes(group: &str) -> bool {
    active().policies.iter().any(|g| g.name == group && g.nodes.is_some())
}

/// Where most of the traffic goes in this mode: a group, or the direct way.
pub fn main_way(mode: &str) -> String {
    let (rest, all) = active().main.clone();
    match mode {
        "direct" => "DIRECT".into(),
        "global" => all,
        _ => rest,
    }
}

/// Whether the last config had any node.
pub fn has_nodes() -> bool {
    !active().nodes.is_empty()
}

/// Whether the kernel with this id still runs.
pub fn runs(id: u64) -> bool {
    kernel().as_ref().is_some_and(|r| r.id == id)
}

/// Puts a renamed subscription to use. Its nodes get new tags, by which the kernel remembers what
/// each group uses, so the choices are made again.
pub fn apply_renamed(dir: &Path, old: &str, new: &str) -> anyhow::Result<()> {
    let (old, new) = (config::tag_prefix(old), config::tag_prefix(new));
    let groups = api().and_then(|a| a.groups()).unwrap_or_default();
    reload(dir)?;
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
    let config = lock(&CONFIG);
    // One that was starting has read the template before.
    if kernel().is_some() {
        drop(config);
        return apply(dir);
    }
    let (api, test) = new_addresses()?;
    write_config(dir, &api, &test).map(put_in)
}

/// Listens at the new addresses once this Mac has kept them for a moment: a change of the network
/// goes through a few.
fn follow_network(dir: &Path) {
    let Some(before) = active().shared.clone() else { return };
    let now = lan::addresses();
    let mut moved = lock(&MOVED);
    if now == before || now.is_empty() {
        *moved = None;
        return;
    }
    let since = match moved.take() {
        Some((addresses, since)) if addresses == now => since,
        _ => Instant::now(),
    };
    if since.elapsed() < SETTLED {
        *moved = Some((now, since));
        return;
    }
    // It is tried again after a while when it fails.
    if !MOVING.swap(true, Ordering::Relaxed) {
        let dir = dir.to_owned();
        std::thread::spawn(move || {
            let _ = journal::failed(&tr!("更换局域网地址失败", "Could not change the LAN address"), apply(&dir));
            MOVING.store(false, Ordering::Relaxed);
        });
    }
}

/// Asks the router of another network for the names there. It takes a while to look.
pub fn follow_router(dir: &Path) -> anyhow::Result<()> {
    let known = active().router;
    if known.is_some_and(|known| system_dns::of_network() != known) { apply(dir) } else { Ok(()) }
}

/// Lets `f` stop the kernel and start another one, which is no crash.
pub fn replacing<T>(f: impl FnOnce() -> T) -> T {
    CHANGING.fetch_add(1, Ordering::Relaxed);
    let result = f();
    CHANGING.fetch_sub(1, Ordering::Relaxed);
    result
}

/// `Err` when no kernel runs any more. `None` when it cannot be read now, or with `only_alive`, which asks
/// the kernel nothing.
pub fn poll(dir: &Path, only_alive: bool) -> Result<Option<Snapshot>, String> {
    let mut guard = kernel();
    // Asked with the lock held: the kernel cannot go or come back meanwhile.
    if CHANGING.load(Ordering::Relaxed) > 0 {
        return Ok(None);
    }
    let Some(running) = guard.as_mut() else { return Err(tr!("内核已停止", "The kernel stopped")) };
    if let Some(reason) = running.process.exited() {
        *guard = None;
        relays::close();
        gateway::keep_awake(false);
        journal::warn(&tr!("内核意外停止：{reason}", "The kernel stopped unexpectedly: {reason}"));
        return Err(reason);
    }
    running.wake(sleep::total());
    gateway::keep_awake(true);
    if only_alive {
        return Ok(None);
    }
    let snapshot = running.monitor.as_mut().and_then(|m| m.poll().ok());
    drop(guard);
    let _ = core_lib::log::trim(dir);
    if let (Some(own), Some(snapshot)) = (active().shared.clone(), &snapshot) {
        devices::note(&own, snapshot);
    }
    if relays::is_due() {
        std::thread::spawn(|| relays::open(&active().ports));
    }
    follow_network(dir);
    networks::follow(dir);
    if lock(&TIDIED).is_none_or(|at| at.elapsed() > TIDY_EVERY) {
        *lock(&TIDIED) = Some(Instant::now());
        let dir = dir.to_owned();
        std::thread::spawn(move || {
            journal::failed(&tr!("清理日志失败", "Could not tidy the logs"), core_lib::log::expire(&dir))
        });
    }
    if lock(&NEXT_END).take_if(|end| *end <= now()).is_some() {
        let dir = dir.to_owned();
        std::thread::spawn(move || {
            if journal::failed(
                &tr!("清除到期的规则失败", "Could not remove rules that ended"),
                crate::rules::expire(&dir),
            )
            .is_err()
            {
                lock(&NEXT_END).get_or_insert(now() + EXPIRE_AGAIN);
            }
        });
    }
    if let Some(snapshot) = &snapshot {
        let own = active().shared.clone().unwrap_or_default();
        records::add(dir, snapshot, |from| {
            from.parse::<Ipv4Addr>().is_ok_and(|ip| ip.is_private() && !own.is_empty() && !own.contains(&ip))
        });
        let heard = snapshot.moved_by.iter().filter(|(_, _, moved)| moved.1 > 0);
        lock(&HEARD).extend(heard.map(|(node, _, _)| (node.clone(), Instant::now())));
        let mut closed = lock(&CLOSED);
        for connection in &snapshot.ended {
            closed
                .push_front((Connection { upload_rate: 0, download_rate: 0, ..connection.clone() }, SystemTime::now()));
        }
        closed.truncate(MAX_CLOSED);
    }
    Ok(snapshot)
}

/// The memory the app takes, and the kernel while one runs.
pub fn memory() -> anyhow::Result<(Option<Memory>, Option<Memory>)> {
    let id = kernel().as_ref().map(|r| r.process.id());
    Ok((memory_of(std::process::id())?, id.map(memory_of).transpose()?.flatten()))
}

/// Those that ended and those a rule refused, the last first.
pub fn closed() -> Vec<(Connection, SystemTime)> {
    let mut all: Vec<_> = lock(&CLOSED).iter().chain(lock(&BLOCKED).iter()).cloned().collect();
    all.sort_by_key(|(_, end)| std::cmp::Reverse(*end));
    all
}

pub fn clear_closed() {
    lock(&CLOSED).clear();
    lock(&BLOCKED).clear();
}

/// Keeps a connection that a rule refused, which the kernel's list never has. A program that tries again and
/// again is there once.
fn note_blocked(rule: String, to: &Destination) {
    let host = if to.host.is_empty() { to.addresses.first().map(IpAddr::to_string) } else { Some(to.host.clone()) };
    let Some(host) = host.map(|h| format!("{h}:{}", to.port)) else { return };
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let path = to.process_path.as_str();
    let connection = Connection {
        id: format!("blocked-{}", COUNT.fetch_add(1, Ordering::Relaxed)),
        host,
        process: core_lib::api::process_name(path).to_owned(),
        app: core_lib::api::app_of(path).unwrap_or_default().to_owned(),
        process_path: path.to_owned(),
        chain: vec![rules::REJECT.into()],
        rule,
        start: core_lib::journal::now_utc(),
        source: to.source.clone(),
        network: if to.is_udp { "udp" } else { "tcp" }.into(),
        ..Connection::default()
    };
    let ip = |c: &Connection| c.source.rsplit_once(':').map(|(ip, _)| ip.to_owned());
    let mut blocked = lock(&BLOCKED);
    blocked.retain(|(c, _)| (&c.host, &c.process, ip(c)) != (&connection.host, &connection.process, ip(&connection)));
    blocked.push_front((connection, SystemTime::now()));
    blocked.truncate(MAX_BLOCKED);
}

/// Does nothing while one runs.
pub fn start(dir: &Path) -> anyhow::Result<()> {
    WANTED.store(true, Ordering::Relaxed);
    run(dir)
}

/// The same for one that was running, unless the user stops it meanwhile.
pub fn run(dir: &Path) -> anyhow::Result<()> {
    let _config = lock(&CONFIG);
    if kernel().as_mut().is_some_and(|r| r.process.exited().is_none()) {
        return Ok(());
    }
    std::fs::create_dir_all(dir)?;
    if settings::load(dir)?.tun && !settings::is_authorized(dir) {
        bail!(tr!("TUN 需要先在设置中授权内核", "Authorize the kernel in Settings before you use TUN"));
    }
    stop_leftover(&binary(dir), dir)?;
    own_cache(dir)?;
    // No kernel reads the files of earlier configs any more.
    let _ = std::fs::remove_dir_all(dir.join(slots::FOLDER));
    let (api, test) = new_addresses()?;
    put_in(write_config(dir, &api, &test)?);
    let start = Instant::now();
    spawn(dir, api, test)?;
    let version = core_lib::update::installed(&binary(dir)).unwrap_or_default();
    journal::info(&tr!(
        "内核 {version} 已启动，用时 {:.1} 秒",
        "Kernel {version} started in {:.1} s",
        start.elapsed().as_secs_f32()
    ));
    Ok(())
}

/// Runs a kernel with the config that is there, and what follows it.
fn spawn(dir: &Path, api: Api, test: TestEntry) -> anyhow::Result<()> {
    static LAST: AtomicU64 = AtomicU64::new(0);
    let id = LAST.fetch_add(1, Ordering::Relaxed) + 1;
    let process = Process::spawn(&binary(dir), &dir.join(CONFIG_FILE), dir)?;
    {
        let mut kernel = kernel();
        // Whoever stops it says so first, and then looks here.
        if !is_wanted() {
            bail!(tr!("已停止", "Stopped"));
        }
        // Kept before it is ready, so quitting meanwhile stops it.
        *kernel = Some(Running { id, process, api: api.clone(), test, monitor: None, slept: sleep::total() });
    }
    wait_until_ready(&api, None).map_err(name_holder)?;
    let dir = dir.to_owned();
    let (own_dir, own_api) = (dir.clone(), api.clone());
    std::thread::spawn(move || speed::keep(&own_dir, &own_api, id));
    std::thread::spawn(move || count_hits(&dir, &api, id));
    Ok(())
}

/// Adds to the kernel's words about a port in use which program has it.
fn name_holder(error: anyhow::Error) -> anyhow::Error {
    let text = error.to_string();
    let place = text.split_once(": bind: address already in use").map(|(before, _)| before);
    let port = place.and_then(|p| p.rsplit(':').next()?.parse().ok());
    match port.and_then(holder_of) {
        Some(name) => anyhow::anyhow!(tr!("{text}（占用端口的是 {name}）", "{text} (the port is used by {name})")),
        None => error,
    }
}

/// Takes over what a kernel that ran as root remembers. The file is root's, and one that runs as the user
/// would not start with it.
fn own_cache(dir: &Path) -> std::io::Result<()> {
    let cache = dir.join(CACHE_FILE);
    let opened = std::fs::OpenOptions::new().write(true).open(&cache);
    if !opened.is_err_and(|e| e.kind() == ErrorKind::PermissionDenied) {
        return Ok(());
    }
    let own = cache.with_extension("own");
    // Not a copy of the file, which would keep who may write it.
    std::fs::write(&own, std::fs::read(&cache)?)?;
    std::fs::rename(own, cache)
}

/// Puts what changed to use. A config that comes out the same leaves the kernel, and with it the
/// open connections, alone: the kernel reads changed rules by itself.
pub fn apply(dir: &Path) -> anyhow::Result<()> {
    let chosen = chosen_nodes();
    reload(dir)?;
    note_lost(chosen);
    Ok(())
}

/// Puts the config to use, or leaves all as it was when the kernel does not take it.
fn reload(dir: &Path) -> anyhow::Result<()> {
    let _config = lock(&CONFIG);
    // All the way: a kernel that ends over the config is there again before anybody misses it.
    replacing(|| load_anew(dir))
}

fn load_anew(dir: &Path) -> anyhow::Result<()> {
    let Some((api, test)) = addresses() else { return Ok(()) };
    let path = dir.join(CONFIG_FILE);
    let (before, was, next_end) = (std::fs::read(&path)?, active(), *lock(&NEXT_END));
    let result = write_config(dir, &api, &test).and_then(|new| {
        put_in(new);
        if std::fs::read(&path)? == before {
            // A limit alone is none of the kernel's.
            relays::open(&active().ports);
            return Ok(());
        }
        journal::info(&tr!("配置有变化，内核重新加载", "The config changed; the kernel reloads it"));
        take_over(dir, &api)
    });
    result.or_else(|error| {
        let is_same = std::fs::read(&path).is_ok_and(|now| now == before);
        // One that refused the config before it let go of the old one still has that.
        let still_runs = kernel().is_some() && (is_same || error.is::<Refused>());
        lock(&ACTIVE).clone_from(&was);
        *lock(&NEXT_END) = next_end;
        let back = write_private(&path, &before).and_then(|()| was.slots.publish(dir)).and_then(|()| {
            if still_runs {
                relays::open(&was.ports);
                return Ok(());
            }
            bring_back(dir, api, test)
        });
        let _ = journal::failed(&tr!("没有回到原来的配置", "Could not go back to the config before"), back);
        journal::failed(&tr!("重新加载失败", "Reload failed"), Err(error))
    })
}

fn addresses() -> Option<(Api, TestEntry)> {
    kernel().as_ref().map(|r| (r.api.clone(), r.test.clone()))
}

/// Has the running kernel read the config again.
fn take_over(dir: &Path, api: &Api) -> anyhow::Result<()> {
    let from = core_lib::log::size(dir);
    if let Some(running) = kernel().as_mut() {
        running.monitor = None;
        running.process.reload()?;
    }
    wait_until_ready(api, Some((dir, from)))
}

/// Uses the config before again, with a new kernel when the one there was has ended over the other.
fn bring_back(dir: &Path, api: Api, test: TestEntry) -> anyhow::Result<()> {
    if kernel().is_some() {
        return take_over(dir, &api);
    }
    if !WANTED.load(Ordering::Relaxed) {
        return Ok(());
    }
    spawn(dir, api, test)?;
    journal::info(&tr!("内核用原来的配置重新启动了", "The kernel started again with the config before"));
    Ok(())
}

/// Whether this template would end all connections, as the kernel would have to load its config anew.
pub fn closes_connections(dir: &Path, wanted: &Value) -> anyhow::Result<bool> {
    let Some((api, test)) = addresses() else { return Ok(false) };
    let store = Store::load(&dir.join(STORE_FILE))?;
    let draft = draft(dir, wanted.clone(), &api)?;
    let (_, config) = core_lib::kernel::render(&draft.template, &store.subscriptions, &active().skipped, Some(&test))?;
    Ok(config != std::fs::read(dir.join(CONFIG_FILE))?)
}

/// Refuses rules the kernel could not read, without putting them to use.
pub fn check_rules(dir: &Path, template: &Value) -> anyhow::Result<()> {
    let _config = lock(&CONFIG);
    slots::arrange(&mut template.clone(), dir, None)?.check(dir, &binary(dir))
}

/// A template that is ready to become a config, and what it says of that.
struct Draft {
    template: Value,
    slots: Slots,
    /// All but what comes with the nodes.
    active: Active,
    next_end: Option<u64>,
}

fn draft(dir: &Path, mut template: Value, api: &Api) -> anyhow::Result<Draft> {
    let next_end = rules::next_end(&template);
    // They stay in the template until they are taken out there, and count no more.
    rules::expire(&mut template, now())?;
    let mut active = Active { policies: groups::list(&template), ..Active::default() };
    fill(dir, &mut template, api, &mut active)?;
    relays::step_back(&mut template)?;
    active.ports = ports::list(&template);
    active.main.1 = rules::global(&template).unwrap_or_default();
    let config = dir.join(CONFIG_FILE);
    let in_use = kernel().is_some().then(|| std::fs::read(&config).ok()).flatten();
    let in_use: Option<Value> = in_use.and_then(|bytes| serde_json::from_slice(&bytes).ok());
    let slots = slots::arrange(&mut template, dir, in_use.as_ref())?;
    Ok(Draft { template, slots, active, next_end })
}

/// Writes the config and all its files. `put_in` then takes over what there is to know of it.
fn write_config(dir: &Path, api: &Api, test: &TestEntry) -> anyhow::Result<(Active, Option<u64>)> {
    gateway::note_settings(dir);
    let store = Store::load(&dir.join(STORE_FILE))?;
    let Draft { template, slots, mut active, next_end } = draft(dir, load_template(dir)?, api)?;
    slots.check(dir, &binary(dir))?;
    slots.prepare(dir)?;
    let (built, skipped) = core_lib::kernel::write_config(
        &binary(dir),
        &template,
        &store.subscriptions,
        Some(test),
        &dir.join(CONFIG_FILE),
    )?;
    slots.publish(dir)?;
    let rest = built.config["route"]["final"].as_str().unwrap_or(networks::MAIN).to_owned();
    let all = Some(active.main.1).filter(|all| !all.is_empty());
    active.main = (rest.clone(), all.unwrap_or(rest));
    active.rules = built.config["route"]["rules"].as_array().cloned().unwrap_or_default();
    (active.nodes, active.skipped, active.slots) = (Nodes::of(built), skipped, slots);
    Ok((active, next_end))
}

fn put_in((active, next_end): (Active, Option<u64>)) {
    relays::release(&active.ports);
    *lock(&NEXT_END) = next_end;
    *lock(&ACTIVE) = Arc::new(active);
}

/// The kernel did not take a new config, and goes on with the one it has.
#[derive(Debug)]
struct Refused(String);

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Refused {}

/// Waits for a kernel that starts, or reads its config again, which its log then tells from `news` on: the
/// one before answers until that is done.
fn wait_until_ready(api: &Api, news: Option<(&Path, u64)>) -> anyhow::Result<()> {
    let start = Instant::now();
    loop {
        let is_ready = api.is_ready();
        let told = news.and_then(|(dir, from)| core_lib::log::reloaded(dir, from));
        let mut guard = kernel();
        let Some(running) = guard.as_mut() else { bail!(tr!("已停止", "Stopped")) };
        if let Some(reason) = running.process.exited() {
            *guard = None;
            bail!(reason);
        }
        let is_known = news.is_none() || told.is_some() || start.elapsed() > SILENCE;
        if is_ready && is_known {
            running.monitor = Some(Monitor::new(api.clone()));
            drop(guard);
            if let Some(Err(reason)) = told {
                bail!(Refused(reason));
            }
            relays::open(&active().ports);
            return Ok(());
        }
        if start.elapsed() > START_TIMEOUT {
            *guard = None;
            bail!(tr!("内核启动超时", "The kernel took too long to start"));
        }
        drop(guard);
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Counts the rules connections meet, as long as the kernel with this id runs.
fn count_hits(dir: &Path, api: &Api, id: u64) {
    while runs(id) {
        let mut follower = Follower::default();
        for line in api.follow_log().into_iter().flatten() {
            if is_new_connection(&line) {
                BUSY.store(true, Ordering::Relaxed);
            }
            let Some((index, to)) = follower.read(&line) else { continue };
            let active = active();
            let met = active.rules.get(index);
            if let Some(rule) = met.filter(|r| rules::target(r).as_deref() == Some(rules::REJECT)) {
                // One of the user's that counts for a device too says more than that it is one for a device.
                let own = core_lib::devices::own_condition(rule).unwrap_or(rule);
                note_blocked(active.slots.behind(own, &to).map(rules::describe).unwrap_or_default(), &to);
            }
            let rule = met.filter(|r| !config::is_added(r));
            let condition = rule.and_then(|r| active.slots.behind(r, &to)).map(rules::condition_of);
            if let Some(condition) = condition {
                records::with(dir, |r| r.hits.count(condition));
            }
        }
        // It ends when the kernel reloads, and misses some meanwhile.
        BUSY.store(true, Ordering::Relaxed);
        std::thread::sleep(Duration::from_secs(1));
    }
}

/// The user's rule a connection met, in words.
pub fn explain(connection: &Connection) -> String {
    let mut to = Destination::from_pair(&connection.host);
    to.addresses.extend(connection.address.parse::<IpAddr>().ok());
    let path = &connection.process_path;
    to.process_path = path.rsplit_once(" (").map_or(path.as_str(), |(path, _)| path).to_owned();
    match active().slots.explain(&connection.rule, &to) {
        Some(Some(rule)) => rules::describe(rule),
        Some(None) => tr!("已修改的规则", "A rule changed since"),
        None => rules::explain(&connection.rule),
    }
}

/// Tests the nodes behind the members of a group, or every node. Results show as they come. A group
/// that goes by speed chooses anew.
pub fn test(dir: &Path, group: Option<&str>) -> anyhow::Result<()> {
    test_delays(dir, group)?;
    if group.is_some_and(is_by_speed) {
        speed::ask();
    }
    Ok(())
}

pub fn test_delays(dir: &Path, group: Option<&str>) -> anyhow::Result<()> {
    let (entry, nodes) = test_entry()?;
    let wanted: Vec<usize> = match group {
        None => (0..nodes.len()).collect(),
        Some(name) => {
            let groups = api()?.groups()?;
            let group =
                groups.iter().find(|g| g.name == name).context(tr!("没有这个策略组", "No such policy group"))?;
            let behind: Vec<&str> = group.members.iter().map(|m| node_behind(&groups, m)).collect();
            (0..nodes.len()).filter(|i| behind.contains(&nodes[*i].as_str())).collect()
        }
    };
    let url = options::read_test(&load_template(dir)?).url;
    delay::measure_all(&entry, &url, &wanted, |i, delay| note_delay(&nodes, i, delay));
    Ok(())
}

fn note_delay(nodes: &Nodes, index: usize, delay: Option<u32>) {
    if is_current(nodes) {
        lock(&DELAYS).insert(nodes[index].clone(), delay);
        let mut history = lock(&HISTORY);
        let history = history.entry(nodes[index].clone()).or_default();
        history.push_back(delay.unwrap_or(0));
        while history.len() > MAX_HISTORY {
            history.pop_front();
        }
        if delay.is_some() {
            note_answer(&nodes[index]);
        }
    }
}

/// Notes that a node missed several tests in a row.
pub fn note_failure(node: &str) {
    let mut down = lock(&DOWN);
    if !down.contains_key(node) {
        down.insert(node.to_owned(), SystemTime::now());
        journal::warn(&tr!("节点 {node} 连续几次没有响应", "Node {node} missed several tests in a row"));
    }
}

/// A node that was left is not tested until something asks for it, so it may have been back for a while.
fn note_answer(node: &str) {
    if let Some(since) = lock(&DOWN).remove(node) {
        let minutes = since.elapsed().unwrap_or_default().as_secs().div_ceil(60);
        journal::info(&tr!(
            "节点 {node} 又有响应了，距发现故障约 {minutes} 分钟",
            "Node {node} answers again, about {minutes} min after the failure was noticed"
        ));
    }
}

/// Tests the nodes the rules lead to by the user's choice. Gives those that do not answer, or
/// `None` when that says nothing because the network itself is down. Closes what is left on a dead node
/// that an automatic group used before. Unless the user sees the delays, only nodes in doubt are tested.
pub fn failing_nodes(dir: &Path, is_seen: bool) -> anyhow::Result<Option<Vec<String>>> {
    let (entry, nodes) = test_entry()?;
    let (groups, targets) = (api()?.groups()?, targets(dir)?);
    let used = health::in_use(&groups, &targets);
    let connections = kernel().as_ref().and_then(|r| Some(r.monitor.as_ref()?.connections().to_vec()));
    let connections = connections.unwrap_or_default();
    let left = health::left_behind(&groups, &connections);
    let is_busy = BUSY.swap(false, Ordering::Relaxed);
    let (heard, silent) = (lock(&HEARD).clone(), lock(&SILENT).clone());
    let in_doubt = |node: &str| {
        let ago = heard.get(node).map(Instant::elapsed);
        is_seen || health::needs_test(silent.iter().any(|s| s == node), is_busy, ago)
    };
    let is_wanted = |node: &str| (used.contains(&node) || left.iter().any(|(_, n)| *n == node)) && in_doubt(node);
    let wanted: Vec<usize> = (0..nodes.len()).filter(|i| is_wanted(&nodes[*i])).collect();
    let failing = Mutex::new(vec![]);
    let url = options::read_test(&load_template(dir)?).url;
    delay::measure_all(&entry, &url, &wanted, |i, delay| {
        note_delay(&nodes, i, delay);
        if delay.is_none() {
            lock(&failing).push(nodes[i].clone());
        }
    });
    // Under another config the places are those of others.
    if !is_current(&nodes) {
        return Ok(None);
    }
    let mut failing = std::mem::take(&mut *lock(&failing));
    *lock(&SILENT) = failing.clone();
    // The direct way comes after the nodes in the config.
    if !failing.is_empty() && !delay::is_online(&entry, nodes.len()) {
        return Ok(None);
    }
    let dead: Vec<_> = left.iter().filter(|(_, node)| failing.iter().any(|f| f == node)).collect();
    if !dead.is_empty() {
        journal::info(&tr!(
            "断开了留在失效节点上的 {} 个连接",
            "Closed {} connections left on a node that failed",
            dead.len()
        ));
        let api = api()?;
        // One may have ended by itself meanwhile.
        dead.iter().for_each(|(id, _)| drop(api.close(Some(id))));
    }
    failing.retain(|node| used.contains(&node.as_str()));
    Ok(Some(failing))
}

/// The automatic groups that can take over from a node.
pub fn substitutes(dir: &Path, node: &str) -> anyhow::Result<Vec<(String, String)>> {
    Ok(health::rescue(&api()?.groups()?, &targets(dir)?, node))
}

/// A node the user chose that is in no subscription any more, and what its group uses instead.
#[derive(Debug, Clone, PartialEq)]
pub struct Lost {
    pub group: String,
    pub node: String,
    pub now: String,
}

/// Those since the last time this was asked.
pub fn take_lost() -> Vec<Lost> {
    std::mem::take(&mut *lock(&LOST))
}

/// The nodes that groups use by the user's choice, with those groups.
fn chosen_nodes() -> Vec<(String, String)> {
    let active = active();
    let groups = groups().unwrap_or_default().into_iter();
    groups.filter(|g| g.selectable && active.nodes.contains(&g.now)).map(|g| (g.name, g.now)).collect()
}

/// Notes which of these are gone. The kernel then uses the first member of the group without a word, and
/// goes back when the node is there again.
fn note_lost(chosen: Vec<(String, String)>) {
    let active = active();
    let gone: Vec<_> = chosen.into_iter().filter(|(_, node)| !active.nodes.contains(node)).collect();
    if gone.is_empty() {
        return;
    }
    let groups = groups().unwrap_or_default();
    for (group, node) in gone {
        let Some(now) = groups.iter().find(|g| g.name == group).map(|g| g.now.clone()) else { continue };
        journal::warn(&tr!(
            "{group} 选的节点 {node} 已不在订阅里，改用 {now}",
            "{node}, chosen in {group}, is no longer in the subscription; using {now}"
        ));
        lock(&LOST).push(Lost { group, node, now });
    }
}

/// A group that was given over to an automatic one, and what it used before.
pub struct Switch {
    pub group: String,
    pub from: String,
    pub to: String,
}

/// Gives the groups that use `node` over to an automatic one.
/// One that fails is no reason to forget those before it: they are to come back.
pub fn leave(dir: &Path, node: &str) -> anyhow::Result<Vec<Switch>> {
    let (api, mut switches) = (api()?, vec![]);
    let result = leave_each(&api, substitutes(dir, node)?, node, &mut switches);
    if switches.is_empty() { result.map(|()| switches) } else { Ok(switches) }
}

fn leave_each(
    api: &Api,
    substitutes: Vec<(String, String)>,
    node: &str,
    switches: &mut Vec<Switch>,
) -> anyhow::Result<()> {
    for (group, automatic) in substitutes {
        // Its last test may be from before the node failed.
        api.retest(&automatic)?;
        if node_behind(&api.groups()?, &automatic) == node {
            bail!(tr!("{automatic} 中没有其他可用的节点", "{automatic} has no other usable node"));
        }
        let from = api.groups()?.into_iter().find(|g| g.name == group).map(|g| g.now).unwrap_or_default();
        api.select(&group, &automatic)?;
        journal::warn(&tr!(
            "{node} 没有响应，{group} 改用 {automatic}",
            "{node} does not respond; {group} now uses {automatic}"
        ));
        switches.push(Switch { group, from, to: automatic });
    }
    Ok(())
}

/// Gives groups back what they used, but for those the user changed since.
pub fn come_back(switches: Vec<Switch>) -> anyhow::Result<()> {
    let api = api()?;
    let groups = api.groups()?;
    let is_as_left = |s: &Switch| groups.iter().any(|g| g.name == s.group && g.now == s.to);
    switches.iter().filter(|s| is_as_left(s)).try_for_each(|s| {
        journal::info(&tr!("{} 切回 {}", "{} switched back to {}", s.group, s.from));
        api.select(&s.group, &s.from)
    })
}

/// Where nodes are tested, and the nodes by their index there.
pub fn test_entry() -> anyhow::Result<(TestEntry, Nodes)> {
    let entry = kernel().as_ref().map(|r| r.test.clone()).context(tr!("内核未运行", "The kernel is not running"))?;
    Ok((entry, active().nodes.clone()))
}

/// Switches the mode, and closes the connections made under the one before.
pub fn set_mode(mode: &str) -> anyhow::Result<()> {
    let api = api()?;
    api.set_mode(mode)?;
    journal::info(&tr!("模式改为 {mode}", "Mode changed to {mode}"));
    api.close(None)
}

/// How the network does without a node, and through `node` when that is one.
pub fn check_network(dir: &Path, node: &str) -> anyhow::Result<(Quality, Option<Quality>)> {
    let (entry, nodes) = test_entry()?;
    // Without nodes the kernel has no entry for tests: asked there, a good network would look dead.
    if nodes.is_empty() {
        return Ok((delay::plain_quality(), None));
    }
    let index = nodes.iter().position(|n| n == node);
    let url = options::read_test(&load_template(dir)?).url;
    // The direct way comes after the nodes in the config.
    let local = delay::direct_quality(&entry, nodes.len());
    Ok((local, index.map(|index| delay::quality(&entry, index, &url))))
}

/// Whether a node answers, as a delay test asks it.
pub fn answers(dir: &Path, node: &str) -> anyhow::Result<bool> {
    let (entry, nodes) = test_entry()?;
    let index = nodes.iter().position(|n| n == node).context(tr!("没有这个节点", "No such node"))?;
    let url = options::read_test(&load_template(dir)?).url;
    let does = Mutex::new(false);
    delay::measure_all(&entry, &url, &[index], |_, delay| {
        note_delay(&nodes, index, delay);
        *lock(&does) = delay.is_some();
    });
    Ok(*lock(&does))
}

/// Where the traffic goes in the mode in use: where the rules send it, or all of it one way.
fn targets(dir: &Path) -> anyhow::Result<Vec<String>> {
    let mut template = load_template(dir)?;
    match api()?.mode()?.as_str() {
        "direct" => return Ok(vec![]),
        "global" => return Ok(rules::global(&template).into_iter().collect()),
        _ => {}
    }
    rule_groups::leave_out_paused(&mut template)?;
    Ok(rules::list(&template).into_iter().map(|r| r.target).collect())
}

/// The rule an address meets, and the way from its target to a node.
pub fn lookup(dir: &Path, text: &str) -> anyhow::Result<(String, Vec<String>)> {
    let api = api()?;
    let config = serde_json::from_slice(&std::fs::read(dir.join(CONFIG_FILE))?)?;
    let slots = active().slots.clone();
    let found = lookup::find(&api, &config, &slots, port(dir)?, text)?;
    let groups = api.groups()?;
    let way = path(&groups, &found.target).into_iter().map(str::to_owned).collect();
    Ok((found.condition, way))
}

/// The node in use for an address, or in general when that goes directly, and how long the address takes
/// to answer directly and through the node.
pub fn compare(dir: &Path, address: &str) -> anyhow::Result<(String, Option<u32>, Option<u32>)> {
    let host = rules::domain(address.trim());
    if host.is_empty() || host.contains(char::is_whitespace) {
        bail!(tr!("请填写网址或域名", "Enter a URL or a domain"));
    }
    let (entry, nodes) = test_entry()?;
    let groups = api()?.groups()?;
    let (_, way) = lookup(dir, host)?;
    let index = |node: &str| nodes.iter().position(|n| n == node);
    let general = main_way("global");
    let node = way.last().and_then(|n| index(n)).or_else(|| index(node_behind(&groups, &general)));
    let node = node.context(tr!("没有可以比较的节点", "There is no node to compare with"))?;
    // The direct way comes after the nodes in the config.
    let (direct, through) = std::thread::scope(|scope| {
        let direct = scope.spawn(|| delay::first_answer(&entry, nodes.len(), host));
        let through = delay::first_answer(&entry, node, host);
        (direct.join().ok().flatten(), through)
    });
    Ok((nodes[node].clone(), direct, through))
}

/// The last delay of the node behind a member: 0 when it did not answer, `None` when not tested.
pub fn delay_of(groups: &[Group], member: &str) -> Option<u32> {
    lock(&DELAYS).get(node_behind(groups, member)).map(|d| d.unwrap_or(0))
}

/// Ends what an earlier run of the app left behind.
pub fn clean_up(dir: &Path) -> anyhow::Result<()> {
    let _config = lock(&CONFIG);
    if kernel().is_some() {
        return Ok(());
    }
    crate::updates::clear(dir)?;
    stop_leftover(&binary(dir), dir)
}

/// The port programs connect to, from the template's `mixed` inbound.
pub fn port(dir: &Path) -> anyhow::Result<u16> {
    options::port(&load_template(dir)?).context(tr!("模板中没有 mixed 入站", "The template has no mixed inbound"))
}

/// Where the rules send a site, how long its first answer takes, or what kept it from coming.
pub struct Visited {
    pub condition: String,
    pub way: Vec<String>,
    pub answer: Result<u32, (Problem, String)>,
}

/// What ended a connection from this address and port, when it ended over something.
pub fn failure_of(dir: &Path, source: &str) -> anyhow::Result<Option<(Problem, String)>> {
    let Some(number) = core_lib::log::number_of(dir, source)? else { return Ok(None) };
    let line = core_lib::log::search(dir, &Search::new(&format!("error [{number}")), 1)?.pop();
    Ok(line.map(|l| (Problem::of(&l.message), l.message)))
}

/// Opens a site as programs do that use the proxy's port.
pub fn visit(dir: &Path, address: &str) -> anyhow::Result<Visited> {
    let host = rules::domain(address.trim());
    api()?;
    // Without an address for its name no rule may take it, which the visit then says too.
    let (condition, way) = lookup(dir, host).unwrap_or_default();
    let start = core_lib::journal::now();
    let answer = visit::visit(port(dir)?, host).map_err(|(problem, reason)| {
        // The kernel knows more of it than whoever asked. Its lines come in the order of their dates.
        let last = |words: &str| core_lib::log::search(dir, &Search::new(words), 1).unwrap_or_default().pop();
        let said = last(&format!("inbound connection to {host}:443")).and_then(|l| last(&format!("error [{}", l.id)));
        let said = said.filter(|l| format!("{} {}", l.date, l.time).as_str() >= start.get(6..).unwrap_or_default());
        match said {
            Some(line) => (Problem::of(&line.message), line.message),
            None => (problem, reason),
        }
    });
    Ok(Visited { condition, way, answer })
}

/// Refuses a port the kernel could not take, before it ends over it.
pub fn check_port(dir: &Path, wanted: u16) -> anyhow::Result<()> {
    let template = load_template(dir)?;
    let is_own = options::port(&template) == Some(wanted) || ports::list(&template).iter().any(|p| p.port == wanted);
    if !is_own && TcpListener::bind(("127.0.0.1", wanted)).is_err() {
        bail!(tr!(
            "端口 {wanted} 已被 {} 占用",
            "Port {wanted} is used by {}",
            holder_of(wanted).unwrap_or_else(|| tr!("其他软件", "another app"))
        ));
    }
    Ok(())
}

/// Downloads through the running kernel, the way the template has for them.
pub fn downloader() -> anyhow::Result<ureq::Agent> {
    let entry =
        kernel().as_ref().map(|r| r.test.clone()).context(tr!("启动内核后才能更新", "Start the kernel to update"))?;
    // Without nodes the kernel has no entry for tests, and nothing to go through.
    if !has_nodes() {
        return Ok(ureq::Agent::new_with_defaults());
    }
    delay::downloader(&entry).context(tr!("无法通过内核下载", "Could not download through the kernel"))
}

pub fn binary(dir: &Path) -> PathBuf {
    std::env::var_os("SING_BOX").map_or_else(|| dir.join("sing-box"), PathBuf::from)
}

/// As the user wants it: an update that goes on starts none again.
pub fn halt() {
    WANTED.store(false, Ordering::Relaxed);
    stop();
}

pub fn is_wanted() -> bool {
    WANTED.load(Ordering::Relaxed)
}

pub fn stop() {
    relays::close();
    gateway::keep_awake(false);
    let running = kernel().take();
    if running.is_some() {
        journal::info(&tr!("内核已停止", "The kernel stopped"));
    }
    drop(running);
}

/// For quitting, which waits 200 ms at most: signals without waiting for the end.
pub fn terminate() {
    if let Some(running) = kernel().as_ref() {
        running.process.terminate();
    }
}

/// The user's `template.json`, or the one that comes with the app: the fastest node for everything but
/// the local network and mainland China.
pub fn load_template(dir: &Path) -> anyhow::Result<Value> {
    Ok(match std::fs::read(dir.join(TEMPLATE_FILE)) {
        Ok(bytes) => {
            serde_json::from_slice(&bytes).context(tr!("template.json 格式错误", "template.json is damaged"))?
        }
        Err(e) if e.kind() == ErrorKind::NotFound => serde_json::from_str(include_str!("template.json"))?,
        Err(e) => return Err(e).context(tr!("无法读取 template.json", "Could not read template.json")),
    })
}

/// Whether what no rule takes still goes the way that came with the app, through a group nobody changed.
pub fn has_shipped_main_way(template: &Value) -> bool {
    let shipped: Value = serde_json::from_str(include_str!("template.json")).unwrap_or_default();
    let main = |t: &Value| {
        let last = t["route"]["final"].clone();
        t["outbounds"].as_array().into_iter().flatten().find(|o| o["tag"] == last).cloned()
    };
    main(template).is_some() && main(template) == main(&shipped)
}

/// Puts what the settings and this Mac add into a template, and notes it in `active`.
fn fill(dir: &Path, template: &mut Value, api: &Api, active: &mut Active) -> anyhow::Result<()> {
    // The log page needs the times, and what each connection matched.
    template["log"] = json!({ "level": "info", "timestamp": true });
    rule_groups::leave_out_paused(template)?;
    rules::add_modes(template)?;
    rule_sets::use_files(template, dir);
    groups::place(template, &services::places(dir));
    let settings = settings::load(dir)?;
    if !settings.tun {
        config::remove_tun(template);
    } else {
        if settings.block_ipv6 {
            config::block_ipv6(template);
        }
        if settings.public_dns {
            let router = system_dns::of_network();
            if let Some(router) = router {
                config::ask_router(template, router);
            }
            active.router = Some(router);
        }
    }
    let addresses = lan::addresses();
    lan::share(template, settings.share, &addresses, settings.login.as_ref());
    active.shared = (settings.share != Share::Off).then_some(addresses);
    template["experimental"] = json!({
        "clash_api": { "external_controller": format!("127.0.0.1:{}", api.port), "secret": api.secret },
        "cache_file": { "enabled": true, "path": CACHE_FILE, "store_fakeip": true },
    });
    Ok(())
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
        assert!(poll(dir.path(), false).is_err());
        start(dir.path()).unwrap();
        assert_eq!(poll(dir.path(), false).unwrap().unwrap().connections.len(), 3);
        assert!(poll(dir.path(), true).unwrap().is_none());
        // An update that stops it is not taken for a crash.
        replacing(|| {
            stop();
            assert!(poll(dir.path(), false).unwrap().is_none());
            start(dir.path()).unwrap();
        });
        assert!(poll(dir.path(), false).unwrap().is_some());
        assert!(memory().unwrap().1.is_some());

        // A long sleep closes all connections, once, and a short one none.
        let resets = || std::fs::read_to_string(dir.path().join("resets")).unwrap_or_default().len();
        let sleep = |time| {
            let mut guard = kernel();
            let running = guard.as_mut().unwrap();
            running.wake(running.slept + time);
        };
        sleep(LONG_SLEEP / 2);
        sleep(LONG_SLEEP / 2);
        assert_eq!(resets(), 0);
        sleep(LONG_SLEEP);
        sleep(Duration::ZERO);
        assert_eq!(resets(), 1);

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
        // The way most traffic takes follows. Global mode still means the nodes.
        assert_eq!((main_way("rule").as_str(), main_way("global").as_str()), ("DIRECT", "PROXY"));
        let entry = &core_lib::backup::list(dir.path())[0];
        assert_eq!(entry.subscriptions, 1);
        let mut backup = core_lib::backup::load(dir.path(), entry.time).unwrap();
        crate::rules::restore(dir.path(), &backup).unwrap();
        assert_eq!((target().as_str(), reloads()), ("PROXY", 3));
        assert_eq!((main_way("rule").as_str(), main_way("direct").as_str()), ("PROXY", "DIRECT"));
        assert_eq!(core_lib::backup::list(dir.path()).len(), 2);
        // One that does not work changes nothing.
        backup.template["outbounds"] = json!([{ "tag": "X", "type": "selector", "nodes": { "filter": "(" } }]);
        backup.subscriptions.clear();
        assert!(crate::rules::restore(dir.path(), &backup).is_err());
        assert_eq!(target(), "PROXY");
        assert_eq!(crate::subscriptions::load(dir.path()).unwrap().len(), 1);

        // A config the kernel refuses, or ends over, leaves everything as it was.
        let id = || kernel().as_ref().map(|r| r.id);
        let config = || std::fs::read_to_string(dir.path().join(CONFIG_FILE)).unwrap();
        let (first, before, template) = (id(), config(), load_template(dir.path()).unwrap());
        for (wish, stays) in [("refuse", true), ("end", false)] {
            let wrong = crate::rules::change(dir.path(), |t| {
                t["mock"] = json!(wish);
                rules::set_target(t, "final", "DIRECT")
            });
            assert!(wrong.unwrap_err().to_string().contains("mock"));
            assert_eq!((load_template(dir.path()).unwrap(), config() == before), (template.clone(), true));
            assert_eq!((main_way("rule").as_str(), id() == first), ("PROXY", stays));
            assert!(poll(dir.path(), false).unwrap().is_some());
            // The next change finds it in order.
            crate::rules::change(dir.path(), |t| rules::set_target(t, "final", "DIRECT")).unwrap();
            assert_eq!(main_way("rule"), "DIRECT");
            crate::rules::change(dir.path(), |t| rules::set_target(t, "final", "PROXY")).unwrap();
        }
        // Another way for the rest takes a new config, and a word about a rule does not.
        let closes = |f: &dyn Fn(&mut Value) -> anyhow::Result<()>| {
            let mut wanted = load_template(dir.path()).unwrap();
            f(&mut wanted).unwrap();
            closes_connections(dir.path(), &wanted).unwrap()
        };
        assert!(closes(&|t| rules::set_target(t, "final", "DIRECT")));
        assert!(!closes(&|t| rules::add(t, "domain", "a.example", "DIRECT", "", "")));
        // A rule that ended does not count, before it is taken out too.
        let passed = |t: &mut Value| rules::add_until(t, "domain", "old.example", "REJECT", "", now() - 1);
        crate::rules::change(dir.path(), passed).unwrap();
        assert!(!active().slots.contains("old.example"));
        poll(dir.path(), false).unwrap();
        std::thread::sleep(Duration::from_millis(500));
        assert!(!load_template(dir.path()).unwrap().to_string().contains("old.example"));
        // A rule whose set is gone does not come back.
        crate::rules::change(dir.path(), |t| rule_sets::add_own(t, "mine", "+.d.example")).unwrap();
        crate::rules::change(dir.path(), |t| rules::add(t, "rule_set", "mine", "DIRECT", "", "")).unwrap();
        let key = rules::list(&load_template(dir.path()).unwrap())[0].key.clone();
        crate::rules::change(dir.path(), |t| rules::remove(t, &key)).unwrap();
        crate::rules::change(dir.path(), |t| rule_sets::remove(t, "mine")).unwrap();
        let back = crate::rules::change(dir.path(), |t| rules::put_back(t, &key));
        assert!(back.unwrap_err().to_string().contains("没有这个规则集"));
        assert!(poll(dir.path(), false).unwrap().is_some());
        // Nor do nodes stay that the kernel does not go on with.
        let worse = crate::subscriptions::put_to_use(dir.path(), || {
            std::fs::write(dir.path().join(TEMPLATE_FILE), {
                let mut t = template.clone();
                t["mock"] = json!("refuse");
                t.to_string()
            })?;
            let add = |s: &mut Store| s.add_manual("B", "trojan://p@b.example:443#m");
            let ids = crate::subscriptions::change_some(dir.path(), add)?;
            // What the user does to another one meanwhile is not taken back.
            crate::subscriptions::change(dir.path(), |s| s.add_manual("C", "ssr://x\ntrojan://p@c.example:443#m"))?;
            Ok(ids)
        });
        let names =
            |dir: &Path| crate::subscriptions::load(dir).unwrap().into_iter().map(|s| s.name).collect::<Vec<_>>();
        assert!(worse.is_err() && names(dir.path()) == ["A", "C"]);
        crate::subscriptions::change(dir.path(), |s| {
            s.subscriptions.pop();
            Ok(())
        })
        .unwrap();
        // A node with the name of another, in its place, is not that one.
        let (_, known) = test_entry().unwrap();
        assert!(is_current(&known) && !is_current(&Nodes { print: 0, ..known }));
        std::fs::write(dir.path().join(TEMPLATE_FILE), template.to_string()).unwrap();

        let groups = api().unwrap().groups().unwrap();
        assert_eq!((groups[0].name.as_str(), groups[0].now.as_str()), ("PROXY", "自动选择"));
        assert_eq!(node_behind(&groups, "PROXY"), "A / n");
        api().unwrap().select("PROXY", "A / n").unwrap();
        let groups = api().unwrap().groups().unwrap();
        assert_eq!(groups[0].now, "A / n");
        assert_eq!(delay_of(&groups, "A / n"), None);
        assert_eq!(api().unwrap().mode().unwrap(), "rule");
        api().unwrap().set_mode("global").unwrap();
        assert_eq!(api().unwrap().mode().unwrap(), "global");

        // Other programs may do what the user allows, and no more.
        crate::agent::listen(dir.path()).unwrap();
        let ask = |tool: &str, arguments| core_lib::agent::ask(dir.path(), tool, arguments);
        assert!(ask("status", json!({})).is_err());
        crate::settings::change(dir.path(), |s| s.agent = core_lib::agent::Access::Read).unwrap();
        let status = ask("status", json!({})).unwrap();
        assert_eq!((&status["node"], &status["mode"]), (&json!("A / n"), &json!("global")));
        let choice = json!({ "group": "PROXY", "member": "DIRECT" });
        assert!(ask("select", choice.clone()).is_err());
        // Nor do they learn a password.
        let port = core_lib::ports::Port {
            port: 7999,
            outbound: "PROXY".into(),
            rules: vec![],
            note: String::new(),
            login: Some(core_lib::lan::Login { user: "tv".into(), password: "secret".into() }),
            limit: Default::default(),
            inner: None,
        };
        crate::rules::change(dir.path(), |t| core_lib::ports::save(t, None, &port)).unwrap();
        let told = ask("status", json!({})).unwrap();
        assert!(told["ports"][0]["needs_password"] == true && !told.to_string().contains("secret"));
        crate::rules::change(dir.path(), |t| core_lib::ports::remove(t, 7999)).unwrap();
        crate::settings::change(dir.path(), |s| s.agent = core_lib::agent::Access::Control).unwrap();
        // A look at a change makes none, and says what the change then does.
        let dry = ask("select", json!({ "group": "PROXY", "member": "DIRECT", "dry_run": true })).unwrap();
        assert_eq!((&dry["from"], &dry["changed"], dry["done"].is_null()), (&json!("A / n"), &json!(true), true));
        assert_eq!(
            (dry["closes_connections"].as_u64(), ask("status", json!({})).unwrap()["node"].as_str()),
            (Some(3), Some("A / n"))
        );
        let rule = |dry: bool| json!({ "kind": "domain", "value": "a.example", "target": "DIRECT", "dry_run": dry });
        let before = load_template(dir.path()).unwrap();
        assert_eq!(ask("add_rule", rule(true)).unwrap()["replaces"], Value::Null);
        assert_eq!(load_template(dir.path()).unwrap(), before);
        ask("add_rule", rule(false)).unwrap();
        let again = ask("add_rule", rule(false)).unwrap();
        assert_eq!((&again["replaces"], &again["changed"]), (&json!("DIRECT"), &json!(false)));
        assert_eq!(ask("set_mode", json!({ "mode": "global", "dry_run": true })).unwrap()["changed"], false);
        assert_eq!(crate::agent::done().len(), 1);
        ask("select", choice).unwrap();
        assert_eq!(ask("status", json!({})).unwrap()["node"], "DIRECT");
        assert!(ask("select", json!({ "group": "PROXY", "member": "none" })).is_err());
        ask("select", json!({ "group": "PROXY", "member": "A / n" })).unwrap();
        assert!(ask("add_rule", json!({ "kind": "domain", "value": "a.example", "target": "none" })).is_err());
        assert_eq!(crate::agent::done().len(), 2);

        // Changes of the rules wait for the user, and can be taken back.
        let listed = ask("rules", json!({ "search": "a.example" })).unwrap();
        let rule = &listed["rules"][0];
        assert_eq!((&rule["kind"], &rule["value"]), (&json!("domain"), &json!("a.example")));
        let edit = |note: &str| json!({ "reason": "r", "changes": [{ "op": "note", "id": rule["id"], "note": note }] });
        let note = || rules::list(&load_template(dir.path()).unwrap())[0].note.clone();
        ask("edit_rules", edit("one")).unwrap();
        let (first, ..) = crate::agent::waiting().unwrap();
        ask("edit_rules", edit("two")).unwrap();
        assert!(crate::agent::decide(dir.path(), first, true).is_err());
        let (second, ..) = crate::agent::waiting().unwrap();
        assert_eq!((ask("proposal", json!({})).unwrap()["state"].as_str(), note()), (Some("waiting"), String::new()));
        crate::agent::decide(dir.path(), second, true).unwrap();
        assert_eq!((ask("proposal", json!({})).unwrap()["state"].as_str(), note()), (Some("applied"), "two".into()));
        assert!(crate::agent::waiting().is_none() && crate::agent::decide(dir.path(), second, true).is_err());
        crate::agent::undo(dir.path()).unwrap();
        assert!(note().is_empty() && crate::agent::undo(dir.path()).is_err());
        crate::agent::done();
        // What the user visits is allowed apart.
        assert!(ask("usage", json!({})).is_err());
        crate::settings::change(dir.path(), |s| s.agent_usage = true).unwrap();
        assert!(ask("usage", json!({})).unwrap()["uses"].is_array());
        // To look at a change needs no right to make it.
        crate::settings::change(dir.path(), |s| s.agent = core_lib::agent::Access::Read).unwrap();
        let mut dry = edit("three");
        assert!(ask("edit_rules", dry.clone()).is_err());
        dry["dry_run"] = json!(true);
        assert_eq!(ask("edit_rules", dry).unwrap()["closes_connections"], false);
        crate::settings::change(dir.path(), |s| s.agent = core_lib::agent::Access::Control).unwrap();

        // A network has its own mode and way, and leaving it brings back what there was.
        let at = |router: &str, mode: &str, outbound: &str| core_lib::networks::Network {
            router: router.into(),
            name: router.into(),
            mode: mode.into(),
            outbound: outbound.into(),
        };
        let now = || {
            let groups = api().unwrap().groups().unwrap();
            (api().unwrap().mode().unwrap(), groups[0].now.clone())
        };
        let choice = |mode: &str, member: &str| (mode.to_owned(), member.to_owned());
        assert_eq!(now(), choice("global", "A / n"));
        for network in [at("office", "direct", "DIRECT"), at("home", "rule", "")] {
            crate::rules::change(dir.path(), |t| core_lib::networks::save(t, &network)).unwrap();
        }
        crate::networks::enter(dir.path(), "office");
        assert_eq!(now(), choice("direct", "DIRECT"));
        crate::networks::enter(dir.path(), "home");
        assert_eq!(now(), choice("rule", "A / n"));
        // What the user chose there stays, and the rest goes back.
        crate::networks::enter(dir.path(), "office");
        api().unwrap().set_mode("rule").unwrap();
        crate::networks::enter(dir.path(), "elsewhere");
        assert_eq!(now(), choice("rule", "A / n"));
        crate::networks::enter(dir.path(), "elsewhere");
        assert_eq!(now(), choice("rule", "A / n"));
        api().unwrap().set_mode("global").unwrap();

        // A group's new name keeps what it uses.
        let mut group = core_lib::groups::list(&load_template(dir.path()).unwrap()).remove(0);
        group.name = "P".into();
        crate::groups::save(dir.path(), Some("PROXY"), &group).unwrap();
        let after = api().unwrap().groups().unwrap();
        assert_eq!((after[0].name.as_str(), after[0].now.as_str()), ("P", "A / n"));
        // A network still changes it.
        crate::networks::enter(dir.path(), "office");
        assert_eq!(api().unwrap().groups().unwrap()[0].now, "DIRECT");
        // One that does not show its router is none of the user's, and so that one is left.
        crate::networks::enter(dir.path(), "");
        assert_eq!(api().unwrap().groups().unwrap()[0].now, "A / n");
        group.name = "PROXY".into();
        crate::groups::save(dir.path(), Some("P"), &group).unwrap();

        // The settings go with a backup, but for those that need more than a file.
        crate::settings::change(dir.path(), |s| (s.font, s.tun) = ("Menlo".into(), true)).unwrap();
        let kept = crate::backups::current(dir.path()).unwrap();
        crate::settings::change(dir.path(), |s| (s.font, s.tun) = (String::new(), false)).unwrap();
        crate::rules::restore(dir.path(), &kept).unwrap();
        let settings = settings::load(dir.path()).unwrap();
        assert_eq!((settings.font.as_str(), settings.tun), ("Menlo", false));

        let id = store.subscriptions[0].id.clone();
        store.edit(&id, "B", None).unwrap();
        store.save(&dir.path().join(STORE_FILE)).unwrap();
        apply_renamed(dir.path(), "A", "B").unwrap();
        assert_eq!(api().unwrap().groups().unwrap()[0].now, "B / n");
        store.edit(&id, "A", None).unwrap();
        store.save(&dir.path().join(STORE_FILE)).unwrap();
        apply_renamed(dir.path(), "B", "A").unwrap();

        // The mock has no inbounds: the node does not answer, and DIRECT is no node.
        test(dir.path(), Some("PROXY")).unwrap();
        assert_eq!(delay_of(&groups, "A / n"), Some(0));
        assert_eq!(delay_of(&groups, "PROXY"), Some(0));
        assert_eq!(delay_of(&groups, "DIRECT"), None);
        assert!(!answers(dir.path(), "A / n").unwrap());

        terminate();
        let deadline = Instant::now() + Duration::from_secs(5);
        while poll(dir.path(), false).is_ok() {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(20));
        }
        start(dir.path()).unwrap();
        stop();
        assert!(poll(dir.path(), false).is_err());
        goes_back_to_a_backup_over_broken_files();
    }

    /// A part of the test above: a kernel that runs would take these for its own.
    fn goes_back_to_a_backup_over_broken_files() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let mut kept = crate::backups::current(dir).unwrap();
        kept.template["route"]["final"] = json!("DIRECT");
        for broken in [vec![TEMPLATE_FILE], vec![STORE_FILE, settings::FILE]] {
            broken.iter().for_each(|name| std::fs::write(dir.join(name), "{").unwrap());
            // One that is no good leaves them for a person to look at.
            let mut wrong = kept.clone();
            wrong.settings = Some(json!({ "font": 1 }));
            assert!(crate::rules::restore(dir, &wrong).is_err());
            assert!(broken.iter().all(|name| std::fs::read(dir.join(name)).unwrap() == b"{"));
            crate::rules::restore(dir, &kept).unwrap();
            assert_eq!(load_template(dir).unwrap()["route"]["final"], "DIRECT");
            assert!(settings::load(dir).is_ok() && crate::subscriptions::load(dir).is_ok());
        }
        let aside =
            std::fs::read_dir(dir).unwrap().flatten().filter(|f| f.file_name().to_string_lossy().contains("broken"));
        assert_eq!(aside.count(), 3);
    }

    #[test]
    fn names_the_program_at_a_port() {
        let own = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = own.local_addr().unwrap().port();
        let named = |port: u16| {
            name_holder(anyhow::anyhow!("listen tcp 127.0.0.1:{port}: bind: address already in use")).to_string()
        };
        assert!(named(port).contains("占用端口的是 app_native"), "{}", named(port));
        drop(own);
        assert!(named(port).ends_with("in use"));
        assert_eq!(name_holder(anyhow::anyhow!("other")).to_string(), "other");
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
        assert_eq!(failing_nodes(dir.path(), true).unwrap(), Some(vec!["A / dead".to_owned()]));
        assert_eq!(substitutes(dir.path(), "A / dead").unwrap(), [("PROXY".to_owned(), "AUTO".to_owned())]);
        leave(dir.path(), "A / dead").unwrap();
        let groups = api().unwrap().groups().unwrap();
        assert_eq!(node_behind(&groups, "PROXY"), "DIRECT");
        assert_eq!(failing_nodes(dir.path(), true).unwrap(), Some(vec![]));
        stop();
    }

    #[test]
    fn knows_a_failure_until_the_node_answers() {
        let since = || lock(&DOWN).get("A / down").copied();
        note_answer("A / down");
        note_failure("A / down");
        let first = since();
        note_failure("A / down");
        assert!(first.is_some() && since() == first);
        note_answer("A / down");
        assert_eq!(since(), None);
    }

    /// The config a new user starts with. Runs the real sing-box too.
    #[test]
    #[ignore]
    fn takes_what_comes_with_the_app() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        crate::rules::change(dir, |t| options::set_port(t, port)).unwrap();
        // Neither a node nor the rule sets are there yet.
        start(dir).unwrap();
        let now = |name: &str| {
            let groups = api().unwrap().groups().unwrap();
            groups.iter().find(|g| g.name == name).unwrap().now.clone()
        };
        assert_eq!(now("PROXY"), "DIRECT");
        assert!(!crate::rule_sets::update_due(dir, Some(60)).unwrap());
        let links = "trojan://p@127.0.0.1:1#dead";
        crate::subscriptions::change(dir, |store| store.add_manual("A", links)).unwrap();
        apply(dir).unwrap();
        assert_eq!((now("PROXY").as_str(), now("自动选择").as_str()), ("自动选择", "A / dead"));
        // Without its last node the computer is not cut off.
        let clear = |store: &mut Store| {
            store.subscriptions.clear();
            Ok(())
        };
        crate::subscriptions::change(dir, clear).unwrap();
        apply(dir).unwrap();
        assert_eq!(now("PROXY"), "DIRECT");
        // A network has its mode at once, and its way as soon as that has a node.
        let office = core_lib::networks::Network {
            router: "office".into(),
            name: "office".into(),
            mode: "global".into(),
            outbound: "自动选择".into(),
        };
        crate::rules::change(dir, |t| core_lib::networks::save(t, &office)).unwrap();
        let mode = || api().unwrap().mode().unwrap();
        crate::networks::enter(dir, "office");
        assert_eq!((mode().as_str(), now("PROXY").as_str()), ("global", "DIRECT"));
        crate::subscriptions::change(dir, |store| store.add_manual("A", links)).unwrap();
        apply(dir).unwrap();
        api().unwrap().select("PROXY", "A / dead").unwrap();
        crate::networks::enter(dir, "office");
        assert_eq!(now("PROXY"), "自动选择");
        crate::networks::enter(dir, "elsewhere");
        assert_eq!((mode().as_str(), now("PROXY").as_str()), ("rule", "A / dead"));
        // The mode goes back also when the node that was in use there is gone meanwhile.
        crate::networks::enter(dir, "office");
        let renamed = |store: &mut Store| {
            store.subscriptions.clear();
            store.add_manual("A", "trojan://p@127.0.0.1:1#other")
        };
        crate::subscriptions::change(dir, renamed).unwrap();
        apply(dir).unwrap();
        crate::networks::enter(dir, "elsewhere");
        assert_eq!(mode(), "rule");
        crate::rules::change(dir, |t| core_lib::networks::remove(t, "office")).unwrap();
        // A chosen node that goes is told of, and used again when it is back.
        api().unwrap().select("PROXY", "A / other").unwrap();
        take_lost();
        let put = |links: &'static str| {
            let put = move |store: &mut Store| {
                store.subscriptions.clear();
                store.add_manual("A", links)
            };
            crate::subscriptions::change(dir, put).unwrap();
            apply(dir).unwrap();
        };
        put(links);
        let lost = Lost { group: "PROXY".into(), node: "A / other".into(), now: "自动选择".into() };
        assert_eq!((take_lost(), take_lost()), (vec![lost], vec![]));
        put("trojan://p@127.0.0.1:1#other");
        assert_eq!((now("PROXY").as_str(), take_lost()), ("A / other", vec![]));
        // This needs a network: the node here is dead, and the site answers without it.
        let (node, direct, through) = compare(dir, "https://www.baidu.com/x").unwrap();
        assert_eq!((node.as_str(), direct.is_some(), through), ("A / other", true, None));
        api().unwrap().select("PROXY", "自动选择").unwrap();
        crate::subscriptions::change(dir, clear).unwrap();
        apply(dir).unwrap();
        // The rules of an import wait for their sets, which nothing reaches before its nodes are there.
        let (template, config) = (load_template(dir).unwrap(), dir.join("clash.yaml"));
        let text = "proxies:\n  - { name: n, type: trojan, server: 127.0.0.1, port: 1, password: p }\n\
                    rule-providers:\n  ads: { type: http, behavior: domain, url: 'http://127.0.0.1:1/ads.txt' }\n\
                    rules:\n  - RULE-SET,ads,REJECT\n";
        std::fs::write(&config, text).unwrap();
        crate::import::look(dir, config.to_str().unwrap()).unwrap();
        let report = crate::import::bring_in(dir, false).unwrap();
        assert_eq!((report.nodes, report.rules, report.sets.len()), (1, 1, 1));
        assert_eq!(rule_sets::list(&load_template(dir).unwrap(), dir).pop().unwrap().state.failures, 0);
        std::fs::write(dir.join(TEMPLATE_FILE), template.to_string()).unwrap();
        crate::subscriptions::change(dir, clear).unwrap();
        apply(dir).unwrap();
        // Nor is it when the user chose the group by hand, and that is back with the nodes.
        crate::subscriptions::change(dir, |store| store.add_manual("A", links)).unwrap();
        apply(dir).unwrap();
        api().unwrap().select("PROXY", "A / dead").unwrap();
        api().unwrap().select("PROXY", "自动选择").unwrap();
        crate::subscriptions::change(dir, clear).unwrap();
        apply(dir).unwrap();
        assert_eq!(now("PROXY"), "DIRECT");
        api().unwrap().select("PROXY", "DIRECT").unwrap();
        crate::subscriptions::change(dir, |store| store.add_manual("A", links)).unwrap();
        apply(dir).unwrap();
        api().unwrap().select("PROXY", "A / dead").unwrap();
        crate::subscriptions::change(dir, clear).unwrap();
        apply(dir).unwrap();
        crate::subscriptions::change(dir, |store| store.add_manual("A", links)).unwrap();
        apply(dir).unwrap();
        assert_eq!(now("PROXY"), "A / dead");
        // One that ran as root leaves a file that only root may write.
        stop();
        let cache = dir.join(CACHE_FILE);
        std::fs::set_permissions(&cache, std::os::unix::fs::PermissionsExt::from_mode(0o444)).unwrap();
        start(dir).unwrap();
        assert_eq!(now("PROXY"), "A / dead");
        stop();
    }

    /// What the kernel does not go on with leaves all as it was. Needs the kernel only, as `takes_each_change`.
    #[test]
    #[ignore]
    fn keeps_going_with_what_works() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let free = || TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        crate::rules::change(dir, |t| options::set_port(t, free())).unwrap();
        let add = |store: &mut Store| store.add_manual("A", "trojan://p@127.0.0.1:1#good");
        crate::subscriptions::change(dir, add).unwrap();
        crate::rules::change(dir, |t| rules::add_until(t, "domain", "old.example", "REJECT", "", now() - 9)).unwrap();
        start(dir).unwrap();
        let config = || std::fs::read_to_string(dir.join(CONFIG_FILE)).unwrap();
        let id = || kernel().as_ref().map(|r| r.id);
        std::thread::sleep(Duration::from_millis(500));
        assert_eq!(lookup(dir, "old.example").unwrap().0, "其他流量");
        let changed = Instant::now();
        crate::rules::change(dir, |t| rules::set_target(t, "final", "DIRECT")).unwrap();
        assert!(changed.elapsed() < SILENCE, "it is told from the log");
        crate::rules::change(dir, |t| rules::set_target(t, "final", "PROXY")).unwrap();

        // The kernel's check sees no port in use: it ends over that, and is there again with what it had.
        let (before, template, first) = (config(), load_template(dir).unwrap(), id());
        let other = TcpListener::bind("127.0.0.1:0").unwrap();
        let taken = other.local_addr().unwrap().port();
        let wrong = crate::rules::change(dir, |t| options::set_port(t, taken));
        assert!(wrong.unwrap_err().to_string().contains("address already in use"));
        assert!(id().is_some() && id() != first && poll(dir, false).unwrap().is_some());
        assert_eq!((config() == before, load_template(dir).unwrap() == template), (true, true));
        assert_eq!(lookup(dir, "a.example").unwrap().1.last().unwrap(), "A / good");
        // So does a rule that comes back without its set, and the kernel does not even hear of it.
        crate::rules::change(dir, |t| rule_sets::add_own(t, "mine", "+.d.example")).unwrap();
        crate::rules::change(dir, |t| rules::add(t, "rule_set", "mine", "DIRECT", "", "")).unwrap();
        let mine = rules::list(&load_template(dir).unwrap()).into_iter().find(|r| r.value == "mine").unwrap().key;
        crate::rules::change(dir, |t| rules::remove(t, &mine)).unwrap();
        crate::rules::change(dir, |t| rule_sets::remove(t, "mine")).unwrap();
        let now_id = id();
        assert!(crate::rules::change(dir, |t| rules::put_back(t, &mine)).is_err());
        assert!(id() == now_id && poll(dir, true).is_ok());

        // A download with nothing for this kernel in it is a failure, and what there was stays.
        let refused = |name: &str| {
            format!(
                r#"{{"type":"shadowsocks","tag":"{name}","server":"127.0.0.1","server_port":1,"method":"none-such","password":"p"}}"#
            )
        };
        let nodes =
            |all: &[String]| core_lib::parse::parse(&format!(r#"{{"outbounds":[{}]}}"#, all.join(","))).unwrap();
        let file = dir.join("check.json");
        let bad = nodes(&[refused("x")]);
        assert!(core_lib::kernel::refuses_all(&binary(dir), &bad, &file).unwrap().is_some());
        let good = r#"{"type":"trojan","tag":"g","server":"127.0.0.1","server_port":1,"password":"p"}"#.to_owned();
        let mixed = nodes(&[refused("x"), good]);
        assert_eq!(core_lib::kernel::refuses_all(&binary(dir), &mixed, &file).unwrap(), None);
        // Many of a kind cost no more than one.
        let many: Vec<String> = (0..60).map(|i| refused(&format!("x{i}"))).collect();
        crate::subscriptions::change(dir, |store| {
            store.subscriptions[0].nodes = nodes(&many);
            Ok(())
        })
        .unwrap();
        let start = Instant::now();
        apply(dir).unwrap();
        assert!(start.elapsed() < Duration::from_secs(2), "{:?}", start.elapsed());
        assert_eq!(skipped().len(), 60);

        // A port with a limit that another program has opens once that is gone.
        let port = |port: u16| ports::Port {
            port,
            outbound: "DIRECT".into(),
            rules: vec![],
            note: String::new(),
            login: None,
            limit: ports::Limit { down: 1.0, up: 0.0 },
            inner: None,
        };
        crate::rules::change(dir, |t| ports::save(t, None, &port(taken))).unwrap();
        assert_eq!(relays::taken(), [taken]);
        drop(other);
        relays::open(&active().ports);
        assert!(relays::taken().is_empty() && std::net::TcpStream::connect(("127.0.0.1", taken)).is_ok());
        // The user's word counts while it is changed.
        halt();
        assert!(!is_wanted() && poll(dir, true).is_err());
    }

    /// Needs the real kernel. Shares its state with the others, so it runs by itself.
    #[test]
    #[ignore]
    fn opens_sites_by_names_of_the_user() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let mut store = Store::default();
        store.add_manual("Secret", "trojan://p@127.0.0.1:1#Hidden").unwrap();
        store.save(&dir.join(STORE_FILE)).unwrap();
        let mut template = load_template(dir).unwrap();
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        options::set_port(&mut template, port).unwrap();
        template["route"]["final"] = json!("DIRECT");
        core_lib::names::write(&mut template, "a.example 127.0.0.1\n+.corp.example dns 127.0.0.1:9").unwrap();
        std::fs::write(dir.join(TEMPLATE_FILE), template.to_string()).unwrap();
        start(dir).unwrap();

        // The address is this Mac, where nothing listens, or something that is no `a.example`.
        let found = visit(dir, "https://a.example/x").unwrap();
        assert_eq!(found.way, ["DIRECT"]);
        let (problem, reason) = found.answer.unwrap_err();
        assert!(problem == Problem::Tls || reason.contains("127.0.0.1:443"), "{problem:?} {reason}");
        let (problem, reason) = visit(dir, "git.corp.example").unwrap().answer.unwrap_err();
        assert!([Problem::Dns, Problem::Timeout].contains(&problem), "{problem:?} {reason}");

        let report = crate::report::write(dir).unwrap();
        assert!(report.contains("<host>") && !report.contains("127.0.0.1"), "{report}");
        assert!(!report.contains("Secret") && !report.contains("Hidden") && !report.contains("example"), "{report}");
        println!("{report}");
        halt();
    }

    /// A proxy that notes who it is asked for, and says yes to all.
    fn proxy() -> (u16, std::sync::mpsc::Receiver<String>) {
        use std::io::{BufRead, BufReader, Write};
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (seen, all) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let (stream, seen) = (stream.unwrap(), seen.clone());
                std::thread::spawn(move || {
                    let mut reader = BufReader::new(stream.try_clone().unwrap());
                    let mut line = String::new();
                    while reader.read_line(&mut line).is_ok_and(|n| n > 0) {
                        if line.starts_with("CONNECT") {
                            let _ = seen.send(line.split(' ').nth(1).unwrap_or_default().to_owned());
                        }
                        if line == "\r\n" {
                            let _ = (&stream).write_all(b"HTTP/1.1 200 OK\r\n\r\n");
                        }
                        line.clear();
                    }
                });
            }
        });
        (port, all)
    }

    /// Needs the kernel only, as `takes_each_change`.
    #[test]
    #[ignore]
    fn keeps_to_the_way_in_and_out() {
        use std::io::Write;
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let ((entry, at_entry), (landing, _at_landing)) = (proxy(), proxy());
        let node =
            |name: &str, port: u16| json!({ "type": "http", "tag": name, "server": "127.0.0.1", "server_port": port });
        let mut store = Store::default();
        store.add_manual("A", &json!({ "outbounds": [node("in", entry), node("out", landing)] }).to_string()).unwrap();
        store.add_chain("", "A / in", "A / out").unwrap();
        store.save(&dir.join(STORE_FILE)).unwrap();
        let mut template = load_template(dir).unwrap();
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        options::set_port(&mut template, port).unwrap();
        template["route"]["final"] = json!("DIRECT");
        let group = |name: &str, filter: &str, locked: bool| groups::Group {
            name: name.into(),
            choice: Choice::User,
            members: vec!["DIRECT".into()],
            nodes: Some(groups::Nodes { filter: filter.into(), ..Default::default() }),
            locked,
        };
        groups::save(&mut template, None, &group("LOCKED", "^in$", true)).unwrap();
        groups::save(&mut template, None, &group("CHAIN", "→", true)).unwrap();
        rules::add(&mut template, "domain", "chain.example", "CHAIN", "", "").unwrap();
        rules::add(&mut template, "domain_suffix", "locked.example", "LOCKED", "", "").unwrap();
        rules::add(&mut template, "domain", "not.locked.example", "REJECT", "", "").unwrap();
        std::fs::write(dir.join(TEMPLATE_FILE), template.to_string()).unwrap();
        start(dir).unwrap();

        let ask = |host: &str| {
            let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(stream, "CONNECT {host}:443 HTTP/1.1\r\nHost: {host}:443\r\n\r\n").unwrap();
            stream
        };
        let next = |wanted: &str| {
            let is_it = |_: &()| at_entry.recv_timeout(Duration::from_secs(5)).unwrap().starts_with(wanted);
            assert!(std::iter::repeat_n((), 20).any(|()| is_it(&())), "{wanted}");
        };
        for mode in ["rule", "direct", "global"] {
            set_mode(mode).unwrap();
            let _stream = ask("a.locked.example");
            next("a.locked.example:443");
            // The order of the rules holds.
            assert_eq!(lookup(dir, "not.locked.example").unwrap().0, "完整域名 not.locked.example");
        }
        set_mode("direct").unwrap();
        assert_eq!(lookup(dir, "other.example").unwrap().0, "直连模式");
        let members = api().unwrap().groups().unwrap().into_iter().find(|g| g.name == "LOCKED").unwrap().members;
        assert_eq!(members, ["A / in"]);
        assert!(crate::rules::change(dir, |t| rules::set_target(t, "final", "LOCKED")).is_err());
        // In by the one, and asked there for the other.
        let mut stream = ask("chain.example");
        let _ = stream.write_all(b"x");
        next(&format!("127.0.0.1:{landing}"));

        // This Mac by its own address is a device like others. One that goes directly still meets both.
        let Some(address) = lan::addresses().first().copied() else { return halt() };
        crate::lan::set(dir, Share::Proxy).unwrap();
        crate::rules::change(dir, |t| {
            rules::add(t, "domain_suffix", "ads.example", "REJECT", "", "")?;
            let outbound = "DIRECT".into();
            core_lib::devices::save(
                t,
                &core_lib::devices::Device { key: address.to_string(), name: String::new(), outbound },
            )
        })
        .unwrap();
        let as_device = |host: &str| {
            let mut stream = std::net::TcpStream::connect((address, port)).unwrap();
            write!(stream, "CONNECT {host}:443 HTTP/1.1\r\nHost: {host}:443\r\n\r\n").unwrap();
            stream
        };
        // The log is followed again a moment after a new config.
        std::thread::sleep(Duration::from_secs(2));
        for mode in ["rule", "direct"] {
            set_mode(mode).unwrap();
            let _stream = as_device("b.locked.example");
            next("b.locked.example:443");
            clear_closed();
            let _stream = as_device("x.ads.example");
            std::thread::sleep(Duration::from_secs(1));
            let blocked = closed().into_iter().map(|(c, _)| c).find(|c| c.host == "x.ads.example:443").unwrap();
            assert_eq!((blocked.rule.as_str(), blocked.chain), ("域名 ads.example", vec!["REJECT".to_owned()]));
            assert!(blocked.source.starts_with(&address.to_string()) && !blocked.start.is_empty());
        }
        halt();
    }

    /// Everything the pages change, with the kernel that has to take it. Needs the kernel only:
    /// `SING_BOX=/path/to/sing-box cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn takes_each_change() {
        use core_lib::groups::{Choice, Group, Nodes};
        use std::io::{Read, Write};
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let set = |domain: &str| {
            let (from, to) = (dir.join("set.json"), dir.join("set.srs"));
            let text = json!({ "version": 3, "rules": [{ "domain_suffix": [domain] }] }).to_string();
            std::fs::write(&from, text).unwrap();
            let mut compile = std::process::Command::new(binary(dir));
            compile.args(["rule-set", "compile", "-o"]).arg(&to).arg(from);
            assert!(compile.status().unwrap().success());
            to
        };
        let file = set("one.example");
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/set.srs", server.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in server.incoming() {
                let mut stream = stream.unwrap();
                let _ = stream.read(&mut [0; 4096]);
                let body = std::fs::read(&file).unwrap();
                let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                stream.write_all(&[head.as_bytes(), &body].concat()).unwrap();
            }
        });
        let free = || TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let mut store = Store::default();
        store.add_manual("Own", "trojan://p@127.0.0.1:1#HK\ntrojan://p@127.0.0.1:1#JP").unwrap();
        store.save(&dir.join(STORE_FILE)).unwrap();
        let mut template = load_template(dir).unwrap();
        options::set_port(&mut template, free()).unwrap();
        template["route"]["final"] = json!("DIRECT");
        // Downloads take the first group then, and the node here is dead.
        let direct = json!({ "type": "selector", "tag": "OUT", "outbounds": ["DIRECT"] });
        template["outbounds"].as_array_mut().unwrap().insert(0, direct);
        // The rules that come with the app name sets of their own.
        rule_groups::remove(&mut template, "国内").unwrap();
        template["route"]["rule_set"] =
            json!([{ "type": "remote", "tag": "set", "format": "binary", "url": url.clone() }]);
        std::fs::write(dir.join(TEMPLATE_FILE), template.to_string()).unwrap();
        start(dir).unwrap();

        // Rules of each kind.
        let kinds = [
            ("rule_set", "set"),
            ("port", "1-9"),
            ("port", "81"),
            ("domain_keyword", "ads"),
            ("domain", "b.example"),
            ("process_name", "A (b)-c.app"),
        ];
        for (kind, value) in kinds {
            crate::rules::change(dir, |t| rules::add(t, kind, value, "REJECT", "", "")).unwrap();
        }
        assert!(crate::rules::change(dir, |t| rules::add(t, "rule_set", "none", "REJECT", "", "")).is_err());
        // The kernel sees changed rules a moment later.
        let moment = Duration::from_millis(1500);
        std::thread::sleep(moment);
        let way = |address: &str| lookup(dir, address).unwrap().0;
        assert_eq!((way("a.one.example"), way("two.example")), ("规则集 set".into(), "其他流量".into()));

        // A connection outlives changes of plain rules, which are in use all the same.
        let echo = TcpListener::bind("127.0.0.1:0").unwrap();
        let through = |port: u16| {
            let mut stream = std::net::TcpStream::connect(("127.0.0.1", super::port(dir).unwrap())).unwrap();
            stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            write!(stream, "CONNECT 127.0.0.1:{port} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").unwrap();
            let read = stream.read(&mut [0; 1024]);
            read.is_ok_and(|n| n > 0).then_some(stream)
        };
        let echo_port = echo.local_addr().unwrap().port();
        let mut program = through(echo_port).unwrap();
        let (mut server, _) = echo.accept().unwrap();
        let config = || std::fs::read_to_string(dir.join(CONFIG_FILE)).unwrap();
        let before = config();
        let refuse = |t: &mut Value| rules::add(t, "port", &echo_port.to_string(), "REJECT", "", "");
        crate::rules::change(dir, refuse).unwrap();
        crate::rules::change(dir, |t| rules::add(t, "domain", "c.example", "PROXY", "", "")).unwrap();
        std::thread::sleep(moment);
        assert_eq!((way("c.example"), config() == before), ("完整域名 c.example".into(), true));
        // The kernel answers before it looks at the rules, so only the server tells.
        let _refused = through(echo_port);
        std::thread::sleep(Duration::from_millis(300));
        echo.set_nonblocking(true).unwrap();
        assert!(echo.accept().is_err());
        program.write_all(b"still").unwrap();
        let mut heard = [0; 5];
        server.read_exact(&mut heard).unwrap();
        assert_eq!(&heard, b"still");
        // What the kernel could not read is refused, and changes nothing.
        let wrong = crate::rules::change(dir, |t| rules::add(t, "ip_cidr", "1.2.3", "REJECT", "", ""));
        assert!(wrong.unwrap_err().to_string().contains("配置无效"));
        assert_eq!((way("c.example"), config() == before), ("完整域名 c.example".into(), true));
        // Each was counted, the refused one too.
        let hits = |label: &str| {
            let rule = rules::list(&load_template(dir).unwrap()).into_iter().find(|r| r.label == label).unwrap();
            records::with(dir, |r| r.hits.of(&rule.condition).count)
        };
        assert_eq!((hits("完整域名"), hits("端口")), (2, 1));

        // Those of a paused group do not count, and its connections stay.
        crate::rules::change(dir, |t| rules::add(t, "domain", "c.example", "REJECT", "", "Own")).unwrap();
        for (on, met) in [(false, "其他流量"), (true, "完整域名 c.example")] {
            crate::rules::change(dir, |t| rule_groups::set_on(t, "Own", on)).unwrap();
            std::thread::sleep(moment);
            assert_eq!((way("c.example").as_str(), config() == before), (met, true));
        }

        // One that ends goes by itself, and the rule for good decides again. No connection minds either.
        let passing = |t: &mut Value| rules::add_until(t, "domain", "c.example", "DIRECT", "", now() + 2);
        crate::rules::change(dir, passing).unwrap();
        let ways = || rules::list(&load_template(dir).unwrap()).into_iter().filter(|r| r.value == "c.example").count();
        assert_eq!((ways(), config() == before), (2, true));
        std::thread::sleep(Duration::from_secs(3));
        poll(dir, false).unwrap();
        std::thread::sleep(moment);
        assert_eq!((ways(), config() == before), (1, true));

        // So does one the user writes, when they change what is in it.
        crate::rules::change(dir, |t| rule_sets::add_own(t, "mine", "# work\n+.d.example")).unwrap();
        crate::rules::change(dir, |t| rules::add(t, "rule_set", "mine", "DIRECT", "", "")).unwrap();
        assert_eq!((way("a.d.example"), way("e.example")), ("规则集 mine".into(), "其他流量".into()));
        let before = config();
        crate::rules::change(dir, |t| rule_sets::edit(t, "mine", "e.example\nDOMAIN-REGEX,^f[0-9]{1,3}$")).unwrap();
        std::thread::sleep(moment);
        for (address, met) in [("a.d.example", "其他流量"), ("e.example", "规则集 mine"), ("f12", "规则集 mine")]
        {
            assert_eq!(way(address), met, "{address}");
        }
        // A wrong pattern would keep the kernel from its next start.
        let wrong = crate::rules::change(dir, |t| rule_sets::edit(t, "mine", "DOMAIN-REGEX,a(b"));
        assert!(wrong.unwrap_err().to_string().contains("配置无效"));
        assert_eq!((way("e.example"), config() == before), ("规则集 mine".into(), true));

        // A service brings the sets it needs, and uses one that is there already.
        let names = || rule_sets::list(&load_template(dir).unwrap(), dir).into_iter().map(|s| s.name);
        let sets = [("again".to_owned(), url.clone()), ("more".to_owned(), format!("{url}?more"))];
        let add = |t: &mut Value, name: &str| rules::add(t, "rule_set", name, "REJECT", "", "Service");
        crate::rule_sets::add_with_rules(dir, &sets, add).unwrap();
        assert!(names().any(|n| n == "more") && !names().any(|n| n == "again"));
        let first: Vec<String> =
            rules::list(&load_template(dir).unwrap()).into_iter().map(|r| r.value).take(2).collect();
        assert_eq!(first, ["set", "more"]);
        crate::rules::change(dir, |t| rule_groups::remove(t, "Service")).unwrap();
        // One can come from elsewhere, but not from where there is nothing to use.
        crate::rule_sets::set_url(dir, "more", &format!("{url}?other")).unwrap();
        assert!(crate::rule_sets::set_url(dir, "more", "http://127.0.0.1:1/none.srs").is_err());
        let more = rule_sets::list(&load_template(dir).unwrap(), dir).into_iter().find(|s| s.name == "more").unwrap();
        assert!(more.url.unwrap().ends_with("?other"));
        crate::rules::change(dir, |t| rule_sets::remove(t, "more")).unwrap();
        crate::rules::change(dir, |t| rules::add(t, "rule_set", "set", "REJECT", "", "")).unwrap();

        // The sets come from files, and a new one is used without a reload.
        assert!(crate::rule_sets::update(dir, |_| true).unwrap());
        assert!(config().contains("rule-sets"));
        let before = config();
        set("two.example");
        crate::rule_sets::update(dir, |_| true).unwrap();
        std::thread::sleep(Duration::from_secs(1));
        assert_eq!((way("a.one.example"), way("two.example")), ("其他流量".into(), "规则集 set".into()));
        assert_eq!(config(), before);

        // Groups of both kinds, one with a new name that is in use.
        let nodes = Some(Nodes {
            filter: "(?i)hk".into(),
            subscriptions: vec!["Own".into()],
            countries: vec![],
            services: vec![],
        });
        let hk = Group { name: "香港".into(), choice: Choice::Delay, members: vec![], nodes, locked: false };
        crate::groups::save(dir, None, &hk).unwrap();
        let user = Group {
            name: "TV".into(),
            choice: Choice::User,
            members: vec!["香港".into(), "DIRECT".into()],
            nodes: None,
            locked: false,
        };
        crate::groups::save(dir, None, &user).unwrap();
        api().unwrap().select("TV", "DIRECT").unwrap();
        crate::groups::save(dir, Some("TV"), &Group { name: "电视".into(), ..user }).unwrap();
        crate::groups::save(dir, Some("香港"), &Group { name: "HK".into(), ..hk }).unwrap();
        let groups = api().unwrap().groups().unwrap();
        let find = |name: &str| groups.iter().find(|g| g.name == name).unwrap();
        assert_eq!(find("HK").members, ["Own / HK"]);
        assert_eq!((find("电视").now.as_str(), find("电视").members[0].as_str()), ("DIRECT", "HK"));
        // One that takes the nodes in keeps what was chosen, and any of them can be.
        assert!(!takes_nodes("电视"));
        crate::groups::add_nodes(dir, &["电视".into()]).unwrap();
        assert!(takes_nodes("电视"));
        let tv = || api().unwrap().groups().unwrap().into_iter().find(|g| g.name == "电视").unwrap();
        assert_eq!((tv().now.as_str(), &tv().members[2..]), ("DIRECT", &["Own / HK".into(), "Own / JP".into()][..]));
        api().unwrap().select("电视", "Own / JP").unwrap();
        assert_eq!(tv().now, "Own / JP");
        // The kernel remembers that node, but it does not come back by itself with the others.
        let members = vec!["HK".into(), "DIRECT".into()];
        let without = Group { name: "电视".into(), choice: Choice::User, members, nodes: None, locked: false };
        crate::groups::save(dir, Some("电视"), &without).unwrap();
        assert_eq!(tv().now, "HK");
        crate::groups::add_nodes(dir, &["电视".into()]).unwrap();
        assert_eq!((tv().now.as_str(), tv().members.len()), ("HK", 4));
        assert!(crate::rules::change(dir, |t| core_lib::groups::remove(t, "HK")).is_err());
        for name in ["电视", "HK"] {
            crate::rules::change(dir, |t| core_lib::groups::remove(t, name)).unwrap();
        }

        // One that goes by speed is the app's to choose, and leaves a node that does not answer.
        let fast = Group {
            name: "Fast".into(),
            choice: Choice::Speed,
            members: vec!["DIRECT".into()],
            nodes: Some(Nodes::default()),
            locked: false,
        };
        crate::groups::save(dir, None, &fast).unwrap();
        let is_selectable = super::groups().unwrap().iter().find(|g| g.name == "Fast").unwrap().selectable;
        assert!(is_by_speed("Fast") && !is_selectable);
        crate::rules::change(dir, |t| core_lib::groups::remove(t, "Fast")).unwrap();
        assert!(!is_by_speed("Fast"));

        // Other devices reach the proxy at this Mac's own address, and the kernel takes the gateway's config.
        if let Some(address) = lan::addresses().first() {
            assert!(std::net::TcpStream::connect((*address, super::port(dir).unwrap())).is_err());
            crate::lan::set(dir, Share::Proxy).unwrap();
            let port = super::port(dir).unwrap();
            // This Mac by its own address is a device like others: it goes the way of its hardware address.
            let server = TcpListener::bind("0.0.0.0:0").unwrap();
            server.set_nonblocking(true).unwrap();
            let to = server.local_addr().unwrap().port();
            let reaches = |login: &str| {
                let mut stream = std::net::TcpStream::connect((*address, port)).unwrap();
                // One public address of this Mac's own is not to be had, so a name stands in for it.
                write!(stream, "CONNECT 127.0.0.1:{to} HTTP/1.1\r\nHost: x\r\n{login}\r\n").unwrap();
                std::thread::sleep(Duration::from_millis(500));
                server.accept().is_ok()
            };
            assert!(reaches(""));
            let login = core_lib::lan::Login { user: "tv".into(), password: "secret".into() };
            crate::settings::change(dir, |s| s.login = Some(login)).unwrap();
            apply(dir).unwrap();
            assert!(!reaches("") && reaches("Proxy-Authorization: Basic dHY6c2VjcmV0\r\n"));
            crate::settings::change(dir, |s| s.login = None).unwrap();
            let held = |outbound: &str| {
                let device = core_lib::devices::Device {
                    key: address.to_string(),
                    name: String::new(),
                    outbound: outbound.into(),
                };
                crate::rules::change(dir, |t| core_lib::devices::save(t, &device)).unwrap();
                let mut stream = std::net::TcpStream::connect((*address, port)).unwrap();
                write!(stream, "CONNECT 203.0.113.7:80 HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
                std::thread::sleep(Duration::from_millis(400));
                let open = Monitor::new(api().unwrap()).poll().unwrap().connections;
                let from =
                    |c: &&Connection| c.host.starts_with("203.0.113.7") && c.source.starts_with(&address.to_string());
                (open.iter().find(from).map(explain), crate::devices::list(dir).unwrap())
            };
            assert_eq!(held("REJECT").0, None);
            let (rule, devices) = held("DIRECT");
            assert_eq!(rule.as_deref(), Some("设备的线路"));
            assert_eq!((devices.len(), devices[0].device.outbound.as_str()), (1, "DIRECT"));
            held("");
            assert!(crate::lan::set(dir, Share::Gateway).unwrap_err().to_string().contains("TUN"));
            crate::lan::set(dir, Share::Off).unwrap();
            let mut template = load_template(dir).unwrap();
            lan::share(&mut template, Share::Gateway, &[*address], None);
            let built = config::build(&template, &[], &[]).unwrap();
            assert!(built.config.to_string().contains("lan-dns-"));
            let file = dir.join("gateway.json");
            std::fs::write(&file, built.config.to_string()).unwrap();
            assert_eq!(core_lib::kernel::check(&binary(dir), &file).unwrap(), None);
        }

        // A config of another program, with a set the kernel cannot read and one that is not there.
        let list = dir.join("list.txt");
        std::fs::write(&list, "+.three.example\n").unwrap();
        let served = TcpListener::bind("127.0.0.1:0").unwrap();
        let host = served.local_addr().unwrap();
        std::thread::spawn(move || {
            for stream in served.incoming() {
                let mut stream = stream.unwrap();
                let read = stream.read(&mut [0; 4096]);
                let _ = read;
                let body = std::fs::read(&list).unwrap();
                let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                stream.write_all(&[head.as_bytes(), &body].concat()).unwrap();
            }
        });
        let other = dir.join("other.yaml");
        let text = format!(
            "proxies:\n  - {{ name: N, type: trojan, server: 127.0.0.1, port: 1, password: p }}\n\
             proxy-groups:\n  - {{ name: Mine, type: select, proxies: [N, DIRECT] }}\n\
             rule-providers:\n  three: {{ type: http, url: 'http://{host}/three.txt' }}\n  \
             gone: {{ type: http, url: 'http://127.0.0.1:1/x.txt' }}\n\
             rules:\n  - RULE-SET,three,Mine\n  - RULE-SET,gone,Mine\n  - DOMAIN,d.example,Mine\n"
        );
        std::fs::write(&other, text).unwrap();
        let before = load_template(dir).unwrap();
        let report = crate::import::look(dir, other.to_str().unwrap()).unwrap();
        assert_eq!((report.rules, report.sets.len(), load_template(dir).unwrap() == before), (3, 2, true));
        let report = crate::import::bring_in(dir, false).unwrap();
        assert_eq!((report.name.as_str(), report.rules, report.sets.clone()), ("other", 2, vec!["three".to_owned()]));
        assert_eq!((way("a.three.example"), way("d.example")), ("规则集 three".into(), "完整域名 d.example".into()));
        assert_eq!(
            super::groups().unwrap().iter().find(|g| g.name == "Mine").unwrap().members,
            ["DIRECT", "other / N"]
        );
        crate::rules::change(dir, |t| core_lib::rule_groups::remove(t, "other")).unwrap();
        assert_eq!(way("b.example"), "完整域名 b.example");

        // Another port, but none that is taken.
        let (new, taken) = (free(), TcpListener::bind("127.0.0.1:0").unwrap());
        assert!(check_port(dir, taken.local_addr().unwrap().port()).is_err());
        check_port(dir, new).unwrap();
        crate::rules::change(dir, |t| options::set_port(t, new)).unwrap();
        assert_eq!(port(dir).unwrap(), new);
        assert!(std::net::TcpStream::connect(("127.0.0.1", new)).is_ok());
        assert_eq!(way("b.example"), "完整域名 b.example");

        // A port of its own way goes it whatever the mode says, and closes again.
        let own = |outbound: &str| ports::Port {
            port: free(),
            outbound: outbound.into(),
            rules: vec![],
            note: String::new(),
            login: None,
            limit: Default::default(),
            inner: None,
        };
        let (direct, dead, gone) = (own("DIRECT"), own("Own / HK"), own("Own / gone"));
        for port in [&direct, &dead, &gone] {
            crate::rules::change(dir, |t| ports::save(t, None, port)).unwrap();
        }
        assert!(check_port(dir, direct.port).is_ok());
        set_mode("global").unwrap();
        let target = TcpListener::bind("127.0.0.1:0").unwrap();
        target.set_nonblocking(true).unwrap();
        let to = target.local_addr().unwrap().port();
        for (port, arrives) in [(&gone, false), (&dead, false), (&direct, true)] {
            let mut stream = std::net::TcpStream::connect(("127.0.0.1", port.port)).unwrap();
            write!(stream, "CONNECT 127.0.0.1:{to} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").unwrap();
            std::thread::sleep(Duration::from_millis(500));
            assert_eq!(target.accept().is_ok(), arrives, "{}", port.outbound);
        }
        // Its own rules come before the way for the rest, which is a node that is not there.
        let own = vec![rules::make(&json!({}), "port", &to.to_string(), "DIRECT").unwrap()];
        crate::rules::change(dir, |t| ports::save(t, Some(dead.port), &ports::Port { rules: own, ..dead.clone() }))
            .unwrap();
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", dead.port)).unwrap();
        write!(stream, "CONNECT 127.0.0.1:{to} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").unwrap();
        std::thread::sleep(Duration::from_millis(500));
        assert!(target.accept().is_ok());
        let open = Monitor::new(api().unwrap()).poll().unwrap().connections;
        let rule = open.iter().map(explain).find(|r| r.contains(&dead.port.to_string()));
        assert_eq!(rule, Some(format!("代理端口 {}：端口 {to}", dead.port)));
        // One with a password lets nobody else in.
        let login = Some(core_lib::lan::Login { user: "tv".into(), password: "secret".into() });
        let closed = ports::Port { login, ..direct.clone() };
        crate::rules::change(dir, |t| ports::save(t, Some(direct.port), &closed)).unwrap();
        for (login, arrives) in [("", false), ("Proxy-Authorization: Basic dHY6c2VjcmV0\r\n", true)] {
            let mut stream = std::net::TcpStream::connect(("127.0.0.1", direct.port)).unwrap();
            write!(stream, "CONNECT 127.0.0.1:{to} HTTP/1.1\r\nHost: x\r\n{login}\r\n").unwrap();
            std::thread::sleep(Duration::from_millis(500));
            assert_eq!(target.accept().is_ok(), arrives, "{login}");
        }
        // One with a limit is the app's, which passes on so much a second to where the kernel listens.
        let source = TcpListener::bind("127.0.0.1:0").unwrap();
        let from = source.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for stream in source.incoming() {
                let _ = stream.unwrap().write_all(&vec![7; 500_000]);
            }
        });
        let download = |port: u16| {
            let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(stream, "CONNECT 127.0.0.1:{from} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
            let start = Instant::now();
            let mut all = vec![];
            stream.read_to_end(&mut all).unwrap();
            assert!(all.len() >= 500_000);
            start.elapsed().as_secs_f64()
        };
        let limit = |down: f64| {
            let port = ports::Port { limit: ports::Limit { down, up: 0.0 }, ..direct.clone() };
            crate::rules::change(dir, |t| ports::save(t, Some(direct.port), &port)).unwrap();
        };
        limit(4.0);
        let slow = download(direct.port);
        assert!((0.7..1.8).contains(&slow), "{slow}");
        let before = config();
        limit(40.0);
        assert!(download(direct.port) < 0.5 && config() == before);
        limit(0.0);
        assert!(download(direct.port) < 0.5 && config() != before);
        set_mode("rule").unwrap();
        crate::rules::change(dir, |t| ports::remove(t, direct.port)).unwrap();
        assert!(std::net::TcpStream::connect(("127.0.0.1", direct.port)).is_err());
        assert_eq!(way("b.example"), "完整域名 b.example");

        // A set that is there is added, and one that is not is not.
        assert!(crate::rule_sets::add(dir, "gone", "http://127.0.0.1:1/x.srs").is_err());
        crate::rule_sets::add(dir, "more", &url).unwrap();
        crate::rules::change(dir, |t| rules::add(t, "rule_set", "more", "PROXY", "", "")).unwrap();
        assert_eq!(way("two.example"), "规则集 more");
        // Both sets have the same in them now, so the later one never matches.
        let covered = core_lib::covered::list(&load_template(dir).unwrap(), dir, &binary(dir));
        assert!(covered.iter().any(|c| c.key.contains(r#"["set"]"#) && c.by == ["规则集 more"]), "{covered:?}");
        stop();
    }
}
