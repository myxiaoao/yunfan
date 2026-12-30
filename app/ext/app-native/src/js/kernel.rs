//! The kernel, and the traffic through it.

use super::{attempt, in_dir, run};
use crate::{claim, journal, kernel, records, settings, speed};
use core_lib::health::NoAddress;
use core_lib::health::verdict;
use core_lib::log::Search;
use core_lib::process::Memory as Used;
use core_lib::tr;
use nsh_core::prelude::*;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// How a way to the network does when it is asked several times.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Quality {
    pub asked: u32,
    pub lost: u32,
    /// Milliseconds an answer takes on average, or `null` without any.
    pub average: Option<u32>,
    /// Milliseconds the answers differ by on average.
    pub jitter: u32,
}

/// Where a slow or broken connection comes from.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct NetworkCheck {
    /// `good`, `offline`, `local` for what lies before the node, or `node`.
    pub verdict: String,
    /// Without a node.
    pub local: Quality,
    /// Through the node, or `null` without one.
    pub node: Option<Quality>,
}

/// A connection through the kernel.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Connection {
    /// Its key.
    pub id: String,
    /// The destination, with its port.
    pub host: String,
    /// The program that opened it, when the system tells.
    pub process: String,
    /// The program's file and its user.
    pub process_path: String,
    /// The app that the program is in, as `A.app`, or empty.
    pub app: String,
    /// The node it goes through, then the groups that led to it.
    pub chain: Vec<String>,
    /// The rule that chose the node, in words.
    pub rule: String,
    /// When it was opened, in RFC 3339.
    pub start: String,
    /// Unix milliseconds of its end, or `null` while it is open.
    pub end: Option<f64>,
    /// The program's end of it.
    pub source: String,
    /// The address behind `host`, or empty.
    pub address: String,
    /// `tcp` or `udp`.
    pub network: String,
    /// Bytes so far.
    pub upload_total: f64,
    /// Bytes so far.
    pub download_total: f64,
    /// Bytes per second.
    pub upload: f64,
    /// Bytes per second.
    pub download: f64,
}

/// The last tests of a node.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct History {
    /// Its name among the members of the groups.
    pub node: String,
    /// Milliseconds, oldest first; 0 when it did not answer.
    pub delays: Vec<u32>,
}

/// Why a connection ended.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Failure {
    /// `dns`, `timeout`, `refused`, `tls` or `other`.
    pub problem: String,
    /// In the words of the kernel.
    pub reason: String,
}

/// The kernel's traffic at one moment.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Snapshot {
    /// Bytes since the kernel started.
    pub upload: f64,
    /// Bytes since the kernel started.
    pub download: f64,
    /// Bytes per second.
    pub upload_rate: f64,
    /// Bytes per second.
    pub download_rate: f64,
    /// The open connections, oldest first.
    pub connections: Vec<Connection>,
}

/// A policy group.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Group {
    /// Its name.
    pub name: String,
    /// Whether the user chooses the member; the others go to the fastest by themselves.
    pub selectable: bool,
    /// Whether the fastest is the one that downloads fastest, and not the one with the shortest delay.
    pub by_speed: bool,
    /// Whether its traffic only ever goes through a node.
    pub locked: bool,
    /// Whether it is made to hold nodes, though none may fit it now.
    pub takes_nodes: bool,
    /// The member in use.
    pub now: String,
    /// Nodes and other groups.
    pub members: Vec<Member>,
}

/// A member of a group.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Member {
    /// A node, with its subscription's name in front, or a group.
    pub name: String,
    /// Milliseconds in the last test of the node behind it; 0 when it did not answer.
    pub delay: Option<u32>,
    /// Bytes a second in its last download, which only groups that go by speed make.
    pub speed: Option<f64>,
    /// Why it cannot answer: `ipv4` when its server has no such address, and `unknown` when its name leads nowhere.
    pub problem: Option<String>,
}

/// A group that was given over to an automatic one.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Switch {
    /// The group.
    pub group: String,
    /// What it used before.
    pub from: String,
    /// The automatic group it uses now.
    pub to: String,
}

#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Lost {
    /// The group.
    pub group: String,
    /// The node the user chose there, which no subscription has any more.
    pub node: String,
    /// What the group uses instead.
    pub now: String,
}

/// The bytes of memory that programs take.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Memory {
    /// The app itself, or 0 when the system does not tell.
    pub app: f64,
    /// The kernel, or `null` while none runs.
    pub kernel: Option<f64>,
    /// Whether that of the kernel includes what it shares with other programs, as for one that runs as root.
    pub kernel_with_shared: bool,
}

/// The one sing-box process the app runs.
#[module]
pub struct Kernel;

#[module]
impl Kernel {
    /// Whether no other Yunfan runs, to be asked before anything else. Otherwise the window of that one opens.
    pub async fn is_only() -> Result<bool, String> {
        let Some(dir) = nsh_core::data_dir() else { return Ok(true) };
        attempt(move || claim::is_only(&dir)).await
    }

    /// Starts it with the enabled subscriptions; resolves once it serves traffic.
    pub async fn start() -> Result<(), String> {
        in_dir(|dir| journal::failed(&tr!("内核启动失败", "The kernel did not start"), kernel::start(dir))).await
    }

    /// Ends a kernel left running by an app that was killed.
    pub async fn clean_up() -> Result<(), String> {
        in_dir(kernel::clean_up).await
    }

    /// Stops it; resolves once it ended.
    pub async fn stop() -> Result<(), String> {
        run(kernel::halt).await
    }

    /// Asks it to end without waiting, for when the app quits.
    pub fn terminate() {
        if let Some(dir) = nsh_core::data_dir() {
            settings::release_system(&dir);
            records::save(&dir);
        }
        kernel::terminate();
        journal::info(&tr!("云帆已退出", "Yunfan quit"));
    }

    /// Rejects with the reason when it ended by itself. Gives `null` when it cannot be read now, and
    /// lists the connections with `connections`. Those that ended between two calls go to `closed`.
    /// With `only_alive` it looks for no more than whether it runs, and gives `null`.
    pub async fn poll(connections: bool, only_alive: bool) -> Result<Option<Snapshot>, String> {
        let dir: PathBuf = nsh_core::data_dir().ok_or(tr!("没有数据目录", "There is no data folder"))?;
        let snapshot = run(move || kernel::poll(&dir, only_alive)).await??;
        Ok(snapshot.map(|s| Snapshot {
            upload: s.upload_total as f64,
            download: s.download_total as f64,
            upload_rate: s.upload_rate as f64,
            download_rate: s.download_rate as f64,
            connections: s.connections.into_iter().filter(|_| connections).map(connection).collect(),
        }))
    }

    /// How much memory the app and the kernel take now.
    pub async fn memory() -> Result<Memory, String> {
        let (app, kernel) = attempt(kernel::memory).await?;
        let bytes = |m: Used| match m {
            Used::Own(bytes) | Used::WithShared(bytes) => bytes as f64,
        };
        Ok(Memory {
            app: app.map(bytes).unwrap_or_default(),
            kernel: kernel.map(bytes),
            kernel_with_shared: matches!(kernel, Some(Used::WithShared(_))),
        })
    }

    /// The last connections that ended, newest first.
    pub async fn closed() -> Result<Vec<Connection>, String> {
        let ended = |(c, end): (core_lib::api::Connection, SystemTime)| {
            let end = end.duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as f64;
            Connection { end: Some(end), ..connection(c) }
        };
        run(move || kernel::closed().into_iter().map(ended).collect()).await
    }

    /// Forgets those.
    pub fn clear_closed() {
        kernel::clear_closed();
    }

    /// Tests the nodes in use, and gives those that do not answer; `null` when the network is down.
    /// Unless the user sees the delays, those that just sent something or that nobody uses are left out.
    pub async fn failing_nodes(is_seen: bool) -> Result<Option<Vec<String>>, String> {
        in_dir(move |dir| kernel::failing_nodes(dir, is_seen)).await
    }

    /// Notes in the log that a node has failed. That it answers again is noted by the test that finds it.
    pub async fn note_failure(node: String) -> Result<(), String> {
        run(move || kernel::note_failure(&node)).await
    }

    /// The automatic group that can take over from a node, when there is one.
    pub async fn substitute(node: String) -> Result<Option<String>, String> {
        in_dir(move |dir| Ok(kernel::substitutes(dir, &node)?.into_iter().next().map(|(_, automatic)| automatic))).await
    }

    /// Lets automatic groups take over from a node.
    pub async fn leave(node: String) -> Result<Vec<Switch>, String> {
        let switches = in_dir(move |dir| kernel::leave(dir, &node)).await?;
        Ok(switches.into_iter().map(|s| Switch { group: s.group, from: s.from, to: s.to }).collect())
    }

    /// Undoes what `leave` did, but for groups the user changed since. Whether there was any other.
    pub async fn come_back(switches: Vec<Switch>) -> Result<bool, String> {
        let switch = |s: Switch| kernel::Switch { group: s.group, from: s.from, to: s.to };
        attempt(move || kernel::come_back(switches.into_iter().map(switch).collect())).await
    }

    /// The chosen nodes that went since the last call.
    pub async fn take_lost() -> Result<Vec<Lost>, String> {
        let lost = |l: kernel::Lost| Lost { group: l.group, node: l.node, now: l.now };
        Ok(kernel::take_lost().into_iter().map(lost).collect())
    }

    /// Whether the network or `node` is to blame for a slow connection.
    pub async fn check_network(node: String) -> Result<NetworkCheck, String> {
        let (local, through) = in_dir(move |dir| kernel::check_network(dir, &node)).await?;
        let verdict = verdict(&local, through.as_ref()).name();
        let quality = |q: core_lib::delay::Quality| Quality {
            asked: q.asked,
            lost: q.lost,
            average: q.average,
            jitter: q.jitter,
        };
        Ok(NetworkCheck { verdict: verdict.into(), local: quality(local), node: through.map(quality) })
    }

    /// Whether a node answers now.
    pub async fn answers(node: String) -> Result<bool, String> {
        in_dir(move |dir| kernel::answers(dir, &node)).await
    }

    /// `rule`, `global` or `direct`.
    pub async fn mode() -> Result<String, String> {
        attempt(|| kernel::api()?.mode()).await
    }

    /// Where most of the traffic goes in this mode: a group, or the direct way.
    pub async fn main_way(mode: String) -> Result<String, String> {
        Ok(kernel::main_way(&mode))
    }

    /// Switches the mode, and closes the connections made under the one before.
    pub async fn set_mode(mode: String) -> Result<(), String> {
        attempt(move || kernel::set_mode(&mode)).await
    }

    /// Closes one connection, or all without an `id`.
    pub async fn close(id: Option<String>) -> Result<(), String> {
        attempt(move || kernel::api()?.close(id.as_deref())).await
    }

    /// The last lines of its log, oldest first. With words to find, those of the whole week that have them.
    pub async fn logs(search: String) -> Result<Vec<LogLine>, String> {
        lines(move |dir| core_lib::log::search(dir, &Search::new(&search), LOG_LINES)).await
    }

    /// The last warnings and errors, those of the weeks before included, oldest first.
    pub async fn problems(search: String) -> Result<Vec<LogLine>, String> {
        lines(move |dir| core_lib::log::problems(dir, &Search::new(&search), LOG_LINES)).await
    }

    /// What the app itself did, and what went wrong with it, oldest first.
    pub async fn journal(search: String) -> Result<Vec<LogLine>, String> {
        lines(move |dir| core_lib::journal::search(dir, &Search::new(&search), LOG_LINES)).await
    }

    /// Opens a site the way the rules send it.
    pub async fn visit(address: String) -> Result<Visit, String> {
        let v = in_dir(move |dir| kernel::visit(dir, &address)).await?;
        let (delay, problem, reason) = match v.answer {
            Ok(delay) => (Some(delay), "", String::new()),
            Err((problem, reason)) => (None, problem.as_str(), reason),
        };
        Ok(Visit { condition: v.condition, way: v.way, delay, problem: problem.into(), reason })
    }

    /// The number the log knows a connection by, which came from this address and port.
    pub async fn log_number(source: String) -> Result<Option<String>, String> {
        in_dir(move |dir| core_lib::log::number_of(dir, &source)).await
    }

    /// What a connection from this address and port ended over, or `null` when nothing went wrong.
    pub async fn failure_of(source: String) -> Result<Option<Failure>, String> {
        let failure = in_dir(move |dir| kernel::failure_of(dir, &source)).await?;
        Ok(failure.map(|(problem, reason)| Failure { problem: problem.as_str().into(), reason }))
    }

    /// The last tests of each node that had any since the app started.
    pub async fn history() -> Result<Vec<History>, String> {
        let history = run(kernel::history).await?;
        Ok(history.into_iter().map(|(node, delays)| History { node, delays }).collect())
    }

    /// The policy groups, in the order of the config.
    pub async fn groups() -> Result<Vec<Group>, String> {
        let groups = attempt(kernel::groups).await?;
        let member = |m: &String| Member {
            name: m.clone(),
            delay: kernel::delay_of(&groups, m),
            speed: speed::of(m).map(|s| s as f64),
            problem: kernel::no_address(m).map(|why| match why {
                NoAddress::OnlyOther => "ipv4".into(),
                NoAddress::Unknown => "unknown".into(),
            }),
        };
        Ok(groups
            .iter()
            .map(|g| Group {
                name: g.name.clone(),
                selectable: g.selectable,
                by_speed: kernel::is_by_speed(&g.name),
                locked: kernel::is_locked(&g.name),
                takes_nodes: kernel::takes_nodes(&g.name),
                now: g.now.clone(),
                members: g.members.iter().map(member).collect(),
            })
            .collect())
    }

    /// Chooses the member a group uses.
    pub async fn select(group: String, member: String) -> Result<(), String> {
        attempt(move || {
            kernel::api()?.select(&group, &member)?;
            journal::info(&tr!("「{group}」切换到「{member}」", "“{group}” switched to “{member}”"));
            Ok(())
        })
        .await
    }

    /// Tests the delay of a group's members, or of every node; `groups` has the results as they come.
    pub async fn test(group: Option<String>) -> Result<(), String> {
        in_dir(move |dir| kernel::test(dir, group.as_deref())).await
    }
}

const LOG_LINES: usize = 1000;

async fn lines(
    read: impl FnOnce(&Path) -> anyhow::Result<Vec<core_lib::log::Line>> + Send + 'static,
) -> Result<Vec<LogLine>, String> {
    let line = |l: core_lib::log::Line| LogLine {
        date: l.date,
        time: l.time,
        level: l.level,
        id: l.id,
        after: l.after,
        message: l.message,
    };
    Ok(in_dir(read).await?.into_iter().map(line).collect())
}

fn connection(c: core_lib::api::Connection) -> Connection {
    Connection {
        rule: kernel::explain(&c),
        id: c.id,
        host: c.host,
        process: c.process,
        process_path: c.process_path,
        app: c.app,
        chain: c.chain,
        start: c.start,
        end: None,
        source: c.source,
        address: c.address,
        network: c.network,
        upload_total: c.upload as f64,
        download_total: c.download as f64,
        upload: c.upload_rate as f64,
        download: c.download_rate as f64,
    }
}

/// What came of opening a site.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Visit {
    /// The rule it meets, in words.
    pub condition: String,
    /// The groups on its way, and the node or the direct way at the end.
    pub way: Vec<String>,
    /// Milliseconds until its answer, or `null` without any.
    pub delay: Option<u32>,
    /// What kept it from coming: `dns`, `timeout`, `refused`, `tls`, `other`, or empty.
    pub problem: String,
    /// The same in the kernel's words.
    pub reason: String,
}

/// A line of the kernel's log.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct LogLine {
    /// `YYYY-MM-DD`, or empty.
    pub date: String,
    /// `HH:MM:SS`, or empty.
    pub time: String,
    /// `INFO`, `WARN`, `ERROR` and so on, or empty.
    pub level: String,
    /// The number of the connection it is about, or empty.
    pub id: String,
    /// How long that connection had been there, as `4.5s`, or empty.
    pub after: String,
    /// What happened.
    pub message: String,
}
