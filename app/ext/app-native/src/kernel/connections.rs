//! What the kernel tells of connections: those that are over, the rules they met, and why they failed.

use super::*;

/// Ended connections that are kept.
pub(super) const MAX_CLOSED: usize = 500;
pub(super) const MAX_BLOCKED: usize = 200;
/// Connections that ended, newest first, with when they did.
pub(super) static CLOSED: Mutex<VecDeque<(Connection, SystemTime)>> = Mutex::new(VecDeque::new());
/// Those a rule refused.
pub(super) static BLOCKED: Mutex<VecDeque<(Connection, SystemTime)>> = Mutex::new(VecDeque::new());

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
pub(super) fn note_blocked(rule: String, to: &Destination) {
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

/// Counts the rules connections meet, as long as the kernel with this id runs.
pub(super) fn count_hits(dir: &Path, api: &Api, id: u64) {
    while runs(id) {
        let mut follower = Follower::default();
        for line in api.follow_log().into_iter().flatten() {
            if is_new_connection(&line) {
                BUSY.store(true, Ordering::Relaxed);
            }
            note_no_address(&line);
            if core_lib::taildrop::is_news(&line) {
                crate::taildrop::bring(dir);
            }
            let Some((index, to)) = follower.read(&line) else { continue };
            let active = active();
            let met = active.rules.get(index);
            if let Some(rule) = met.filter(|r| rules::target(r).as_deref() == Some(rules::REJECT)) {
                // One of the user's that counts for a device too says more than that it is one for a device.
                let own = core_lib::devices::own_condition(rule).unwrap_or(rule);
                if tailscale::refuses(rule) {
                    crate::tailscale::note(&to);
                }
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

/// What ended a connection from this address and port, when it ended over something.
pub fn failure_of(dir: &Path, source: &str) -> anyhow::Result<Option<(Problem, String)>> {
    let Some(number) = core_lib::log::number_of(dir, source)? else { return Ok(None) };
    let line = core_lib::log::search(dir, &Search::new(&format!("error [{number}")), 1)?.pop();
    Ok(line.map(|l| (Problem::of(&l.message), l.message)))
}
