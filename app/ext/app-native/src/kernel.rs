//! The one kernel the app runs.

mod checks;
mod connections;
mod nodes;
mod probe;
mod setup;
#[cfg(test)]
mod tests;

pub use checks::*;
pub use connections::*;
pub use nodes::*;
pub use probe::*;
pub use setup::*;

use crate::{choices, devices, gateway, journal, networks, records, relays, services, settings, speed};
use anyhow::{Context, bail};
use core_lib::api::{Api, Connection, Group, Monitor, Snapshot, is_new_connection, node_behind, path};
use core_lib::config::{self, Skipped};
use core_lib::delay::{self, Quality, TestEntry};
use core_lib::destination::Destination;
use core_lib::draft::{self, CACHE_FILE, Facts, Tun};
use core_lib::groups::{self, Choice};
use core_lib::hits::Follower;
use core_lib::lan::Share;
use core_lib::log::Search;
use core_lib::process::{Memory, Process, holder_of, memory_of, new_addresses, stop_leftover};
use core_lib::slots::{self, Slots};
use core_lib::subscription::{Store, now, write_private};
use core_lib::tailscale::{self, Tailnet};
use core_lib::tr;
use core_lib::visit::{self, Problem};
use core_lib::{health, lan, lookup, options, ports, rule_groups, rules, sleep, system_dns};
use serde_json::Value;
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
                crate::tailscale::connects();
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
    /// All addresses of this Mac, when the rules keep devices from them that go through it.
    own: Option<Vec<IpAddr>>,
}

static ACTIVE: LazyLock<Mutex<Arc<Active>>> = LazyLock::new(Mutex::default);

/// When logs that are too old were taken out last.
static TIDIED: Mutex<Option<Instant>> = Mutex::new(None);
const TIDY_EVERY: Duration = Duration::from_secs(6 * 60 * 60);

/// Whether the config has other DNS servers or rules than the one before: what the kernel keeps in its cache was the
/// answer of those.
static ASKS_OTHERS: AtomicBool = AtomicBool::new(false);

/// When the next rule ends.
static NEXT_END: Mutex<Option<u64>> = Mutex::new(None);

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

/// The running kernel's API, for calls that should not hold the lock.
pub fn api() -> anyhow::Result<Api> {
    kernel().as_ref().map(|r| r.api.clone()).context(tr!("内核未运行", "The kernel is not running"))
}

/// The groups. The user has nothing to choose in one that goes by speed, though the kernel would let them.
pub fn groups() -> anyhow::Result<Vec<Group>> {
    let mut groups = api()?.groups()?;
    choices::note(&groups);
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

/// Does something at the end of its scope, also when that ends in a panic.
pub struct Finally<F: Fn()>(pub F);

impl<F: Fn()> Drop for Finally<F> {
    fn drop(&mut self) {
        (self.0)();
    }
}

/// Lets `f` stop the kernel and start another one, which is no crash.
pub fn replacing<T>(f: impl FnOnce() -> T) -> T {
    CHANGING.fetch_add(1, Ordering::Relaxed);
    // Were it left behind, nobody would see any more that the kernel ended.
    let _changing = Finally(|| _ = CHANGING.fetch_sub(1, Ordering::Relaxed));
    f()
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
    let monitor = running.monitor.as_mut().filter(|_| !only_alive);
    let snapshot = monitor.and_then(|m| m.poll().ok());
    drop(guard);
    // Each time: by a new address others get past the rules until these know it.
    follow_network(dir);
    if only_alive {
        return Ok(None);
    }
    let _ = core_lib::log::trim(dir);
    choices::keep(dir);
    if let (Some(own), Some(snapshot)) = (active().shared.clone(), &snapshot) {
        devices::note(&own, snapshot);
    }
    if relays::is_due() {
        std::thread::spawn(|| relays::open(&active().ports));
    }
    networks::follow(dir);
    crate::tailscale::follow(dir);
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
        crate::tailscale::follow_links(dir, &snapshot.connections);
        let own = active().shared.clone().unwrap_or_default();
        records::add(dir, snapshot, |from| {
            if tailscale::is_of_tailnet(from) {
                return true;
            }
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
    put_in(write_config(dir, &api, &test, CONFIG_FILE, &binary(dir))?);
    let start = Instant::now();
    spawn(dir, api, test)?;
    let version = core_lib::update::installed(&binary(dir)).unwrap_or_default();
    journal::info(&tr!(
        "内核 {version} 已启动，用时 {:.1} 秒",
        "Kernel {version} started in {:.1} s",
        start.elapsed().as_secs_f32()
    ));
    settings::forget_names(dir);
    let waiting = choices::waiting(dir);
    if !waiting.is_empty() {
        choose_again(waiting);
        choices::done(dir);
    }
    Ok(())
}

/// Runs a kernel with the config that is there, and what follows it.
fn spawn(dir: &Path, api: Api, test: TestEntry) -> anyhow::Result<()> {
    static LAST: AtomicU64 = AtomicU64::new(0);
    let id = LAST.fetch_add(1, Ordering::Relaxed) + 1;
    let config = dir.join(CONFIG_FILE);
    let proxy = config::has_relay_way(&std::fs::read(&config)?).then(|| delay::relay_proxy(&test));
    let process = Process::spawn(&binary(dir), &config, dir, proxy.as_deref())?;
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
    crate::tailscale::connects();
    let dir = dir.to_owned();
    let (own_dir, own_api) = (dir.clone(), api.clone());
    std::thread::spawn(move || speed::keep(&own_dir, &own_api, id));
    std::thread::spawn(move || count_hits(&dir, &api, id));
    Ok(())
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
            if ASKS_OTHERS.swap(false, Ordering::Relaxed) {
                let _ = api.forget_names();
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

/// Switches the mode, and closes the connections made under the one before.
pub fn set_mode(mode: &str) -> anyhow::Result<()> {
    let api = api()?;
    api.set_mode(mode)?;
    journal::info(&tr!("模式改为 {mode}", "Mode changed to {mode}"));
    api.close(None)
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

/// Where tests and downloads go into the running kernel, which it has once it has nodes.
pub fn test_entry() -> Option<TestEntry> {
    let entry = kernel().as_ref().map(|r| r.test.clone());
    entry.filter(|_| has_nodes())
}

/// Downloads through the running kernel, the way the template has for them.
pub fn downloader() -> anyhow::Result<ureq::Agent> {
    if kernel().is_none() {
        bail!(tr!("启动内核后才能更新", "Start the kernel to update"));
    }
    // Without nodes there is nothing to go through.
    let Some(entry) = test_entry() else { return Ok(ureq::Agent::new_with_defaults()) };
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
    // Or a change that goes on would take its end for a crash, and start another that nobody stops.
    WANTED.store(false, Ordering::Relaxed);
    if let Some(running) = kernel().as_ref() {
        running.process.terminate();
    }
}
