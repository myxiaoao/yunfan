//! Which programs went where on the last days, summed up from the kernel's log.

use crate::api::{app_of, process_name};
use crate::config::TEST_INBOUND;
use crate::log;
use anyhow::Result;
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

/// What became of a connection that never went out.
pub const NOWHERE: &str = "REFUSED_OR_FAILED";
/// What stands before the address in the fake networks of the kernel.
const FAKE: &str = "198.1";

#[derive(Debug, Clone, PartialEq)]
pub struct Use {
    /// The app, as `A.app`, or the program; empty when the system did not tell.
    pub program: String,
    pub host: String,
    /// The outbound: a node, or the direct way.
    pub way: String,
    pub count: u64,
}

#[derive(Debug, Default, PartialEq)]
pub struct Usage {
    /// `YYYY-MM-DD HH:MM:SS` of the first line that counts; empty without any.
    pub since: String,
    pub connections: u64,
    /// The most frequent first.
    pub uses: Vec<Use>,
}

#[derive(Default)]
struct Open {
    program: String,
    to: String,
}

/// From the day `from` on, as `YYYY-MM-DD`.
pub fn read(dir: &Path, from: &str) -> Result<Usage> {
    let mut counts: HashMap<(String, String, String), u64> = HashMap::new();
    let mut usage = Usage::default();
    // The kernel gives a name the same address for long, also over a restart.
    let mut names: HashMap<String, String> = HashMap::new();
    for file in log::files(dir) {
        let mut open: HashMap<String, Open> = HashMap::new();
        let mut add = |open: Open, way: &str, host: &str, names: &HashMap<String, String>| {
            let host = names.get(host).map_or(host, String::as_str).to_owned();
            *counts.entry((open.program, host, way.to_owned())).or_default() += 1;
        };
        for line in BufReader::new(File::open(file)?).split(b'\n') {
            let line = line?;
            let line = String::from_utf8_lossy(&line);
            let Some((time, id, message)) = parts(&line) else { continue };
            if let Some((name, address)) = answer(message) {
                names.insert(address.to_owned(), name.to_owned());
            }
            if time < from {
                continue;
            }
            if usage.since.is_empty() || time < usage.since.as_str() {
                usage.since = time.to_owned();
            }
            if let Some((_, path)) = message.split_once("found process path: ") {
                let path = path.rsplit_once(", user: ").map_or(path, |(path, _)| path);
                let program = app_of(path).unwrap_or(process_name(path)).to_owned();
                open.entry(id.to_owned()).or_default().program = program;
            } else if let Some(to) = target(message, "inbound/") {
                // Neither our own tests nor questions for names are the user's.
                if message.contains(&format!("[{TEST_INBOUND}]")) || to.ends_with(":53") {
                    continue;
                }
                open.entry(id.to_owned()).or_default().to = to.to_owned();
            } else if let Some(to) = target(message, "outbound/").or_else(|| packets(message))
                && let Some(found) = open.remove(id).filter(|o| !o.to.is_empty())
            {
                let way =
                    message.split_once('[').and_then(|(_, rest)| rest.split_once("]: ")).map_or("", |(tag, _)| tag);
                // By its name, when the kernel still had it: the program often only had the address.
                let (asked, sent) = (host(&found.to).to_owned(), host(to));
                let host = if names.contains_key(&asked) || sent.is_empty() || is_address(sent) {
                    asked
                } else {
                    sent.to_owned()
                };
                add(found, way, &host, &names);
            }
        }
        for left in open.into_values().filter(|o| !o.to.is_empty()) {
            let to = host(&left.to).to_owned();
            add(left, NOWHERE, &to, &names);
        }
    }
    usage.connections = counts.values().sum();
    let one = |((program, host, way), count)| Use { program, host, way, count };
    usage.uses = counts.into_iter().map(one).collect();
    usage.uses.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| (&a.host, &a.program).cmp(&(&b.host, &b.program))));
    Ok(usage)
}

/// The day and time, the connection and the rest of `+0800 2026-01-02 03:04:05 INFO [123 4ms] message`.
fn parts(line: &str) -> Option<(&str, &str, &str)> {
    let (_, rest) = line.split_once(' ')?;
    let time = rest.get(..19)?;
    let (_, rest) = rest.get(19..)?.split_once(" [")?;
    let (id, message) = rest.split_once("] ")?;
    Some((time, id.split(' ').next()?, message))
}

/// Where a line of a connection from or to somewhere leads.
fn target<'a>(message: &'a str, side: &str) -> Option<&'a str> {
    let (_, to) = message.strip_prefix(side)?.split_once(" connection to ")?;
    Some(to.trim())
}

/// The same for one of packets, as UDP has: the kernel does not say where those lead.
fn packets(message: &str) -> Option<&str> {
    (message.starts_with("outbound/") && message.ends_with(": outbound packet connection")).then_some("")
}

/// The name behind a fake address, from `dns: exchanged A a.example. 1 IN A 198.19.0.2`.
fn answer(message: &str) -> Option<(&str, &str)> {
    let rest = message.strip_prefix("dns: exchanged A ").or(message.strip_prefix("dns: cached A "))?;
    let (name, rest) = rest.split_once(' ')?;
    let address = rest.rsplit(' ').next().filter(|a| a.starts_with(FAKE))?;
    Some((name.trim_end_matches('.'), address))
}

fn host(pair: &str) -> &str {
    pair.rsplit_once(':').map_or(pair, |(host, _)| host).trim_matches(['[', ']'])
}

fn is_address(host: &str) -> bool {
    host.parse::<std::net::IpAddr>().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_up_who_went_where() {
        let dir = tempfile::tempdir().unwrap();
        let line = |day: &str, message: &str| format!("+0800 {day} 10:00:00 INFO {message}\n");
        let went = |day: &str, id: u32, path: &str, to: &str, out: &str| {
            line(day, &format!("[{id} 0ms] inbound/tun[tun]: inbound connection to {to}"))
                + &line(day, &format!("[{id} 0ms] router: found process path: {path}, user: me"))
                + &if out.is_empty() { String::new() } else { line(day, &format!("[{id} 9ms] {out}")) }
        };
        let helper = "/Applications/A.app/Contents/Frameworks/A Helper.app/Contents/MacOS/A Helper";
        let node = "outbound/vless[S / n]: outbound connection to";
        let earlier = went("2026-01-01", 1, "/usr/bin/curl", "198.19.0.2:443", &format!("{node} old.example:443"));
        std::fs::write(dir.path().join("kernel.1.log"), earlier).unwrap();
        let text = [
            line("2026-01-02", "[5 1ms] dns: exchanged A a.example. 1 IN A 198.19.0.2"),
            went("2026-01-02", 1, helper, "198.19.0.2:443", &format!("{node} 203.0.113.7:443")),
            went("2026-01-02", 2, helper, "198.19.0.2:443", &format!("{node} a.example:443")),
            went("2026-01-02", 3, "/usr/bin/curl", "198.19.0.2:443", ""),
            went(
                "2026-01-02",
                4,
                "/usr/bin/ssh",
                "203.0.113.9:22",
                "outbound/direct[DIRECT]: outbound connection to 203.0.113.9:22",
            ),
            line("2026-01-02", "[7 0ms] inbound/tun[tun]: inbound packet connection to 203.0.113.8:123"),
            line("2026-01-02", "[7 0ms] router: found process path: /usr/libexec/timed, user: me"),
            line("2026-01-02", "[7 1ms] outbound/direct[DIRECT]: outbound packet connection"),
            line("2026-01-02", "[6 0ms] inbound/http[delay-test]: [node-0] inbound connection to www.example.com:443"),
            line("2026-01-02", "[6 1ms] outbound/vless[S / n]: outbound connection to www.example.com:443"),
            "not a line\n".into(),
        ]
        .concat();
        std::fs::write(log::path(dir.path()), text).unwrap();
        let usage = read(dir.path(), "2026-01-02").unwrap();
        assert_eq!((usage.connections, usage.since.as_str()), (5, "2026-01-02 10:00:00"));
        let one = |program: &str, host: &str, way: &str, count| Use {
            program: program.into(),
            host: host.into(),
            way: way.into(),
            count,
        };
        assert_eq!(
            usage.uses,
            [
                one("A.app", "a.example", "S / n", 2),
                one("timed", "203.0.113.8", "DIRECT", 1),
                one("ssh", "203.0.113.9", "DIRECT", 1),
                one("curl", "a.example", NOWHERE, 1),
            ]
        );
        assert_eq!(read(dir.path(), "2026-01-01").unwrap().connections, 6);
        assert_eq!(read(dir.path(), "2027-01-01").unwrap(), Usage::default());
    }
}
