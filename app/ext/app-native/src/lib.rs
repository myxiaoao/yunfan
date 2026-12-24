//! What the TSX imports from `app-native`: the kernel and the subscriptions.

mod kernel;
mod rules;
mod settings;
mod subscriptions;

use nsh_core::prelude::*;
use std::path::{Path, PathBuf};

#[native_module("app-native")]
fn native(registry: &mut Registry) {
    registry.module::<Kernel>().module::<Subscriptions>().module::<Settings>().module::<Rules>();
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
    /// The node it goes through.
    pub node: String,
    /// The rule that chose the node.
    pub rule: String,
    /// Bytes per second.
    pub upload: f64,
    /// Bytes per second.
    pub download: f64,
}

/// The kernel's traffic at one moment.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Snapshot {
    /// Bytes since the kernel started.
    pub upload: f64,
    /// Bytes since the kernel started.
    pub download: f64,
    /// The open connections, oldest first.
    pub connections: Vec<Connection>,
}

/// A policy group.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Group {
    /// Its name.
    pub name: String,
    /// Whether the user chooses the member; the kernel does in the others.
    pub selectable: bool,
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
}

/// A subscription and its nodes.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Subscription {
    /// Its key.
    pub id: String,
    /// The name the user gave it.
    pub name: String,
    /// The host it is downloaded from. The full address is a secret.
    pub host: String,
    /// Whether its nodes are in the groups.
    pub enabled: bool,
    /// Minutes between updates; `null` updates by hand only.
    pub interval: Option<u32>,
    /// Unix milliseconds of the last success.
    pub updated: Option<f64>,
    /// Why the last update failed; the nodes are then older.
    pub error: Option<String>,
    /// Bytes used, when the provider tells.
    pub used: Option<f64>,
    /// Bytes allowed, when the provider tells.
    pub total: Option<f64>,
    /// Unix milliseconds of its end, when the provider tells.
    pub expire: Option<f64>,
    /// All its nodes, the unusable ones too.
    pub nodes: Vec<Node>,
}

/// A node of a subscription.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Node {
    /// Its name.
    pub name: String,
    /// Its protocol.
    pub protocol: String,
    /// Why it cannot be used.
    pub issue: Option<String>,
}

/// The one sing-box process the app runs.
#[module]
pub struct Kernel;

#[module]
impl Kernel {
    /// Starts it with the enabled subscriptions; resolves once it serves traffic.
    pub async fn start() -> Result<(), String> {
        in_dir(kernel::start).await
    }

    /// Ends a kernel left running by an app that was killed.
    pub async fn clean_up() -> Result<(), String> {
        in_dir(kernel::clean_up).await
    }

    /// Stops it; resolves once it ended.
    pub async fn stop() -> Result<(), String> {
        run(kernel::stop).await
    }

    /// Asks it to end without waiting, for when the app quits.
    pub fn terminate() {
        kernel::terminate();
    }

    /// Rejects with the reason when it ended by itself. With `connections`, reads them, or gives
    /// `null` when they cannot be read now.
    pub async fn poll(connections: bool) -> Result<Option<Snapshot>, String> {
        let dir: PathBuf = nsh_core::data_dir().ok_or("没有数据目录")?;
        let snapshot = run(move || kernel::poll(&dir, connections)).await??;
        Ok(snapshot.map(|s| Snapshot {
            upload: s.upload_total as f64,
            download: s.download_total as f64,
            connections: s
                .connections
                .into_iter()
                .map(|c| Connection {
                    id: c.id,
                    host: c.host,
                    process: c.process,
                    node: c.node,
                    rule: c.rule,
                    upload: c.upload_rate as f64,
                    download: c.download_rate as f64,
                })
                .collect(),
        }))
    }

    /// Closes one connection, or all without an `id`.
    pub async fn close(id: Option<String>) -> Result<(), String> {
        attempt(move || kernel::api()?.close(id.as_deref())).await
    }

    /// The last lines of its log, oldest first.
    pub async fn logs() -> Result<Vec<LogLine>, String> {
        let lines = in_dir(|dir| core_lib::log::tail(dir, 1000)).await?;
        Ok(lines.into_iter().map(|l| LogLine { time: l.time, level: l.level, message: l.message }).collect())
    }

    /// The policy groups, in the order of the config.
    pub async fn groups() -> Result<Vec<Group>, String> {
        let groups = attempt(|| kernel::api()?.groups()).await?;
        let member = |m: &String| Member { name: m.clone(), delay: kernel::delay_of(&groups, m) };
        Ok(groups
            .iter()
            .map(|g| Group {
                name: g.name.clone(),
                selectable: g.selectable,
                now: g.now.clone(),
                members: g.members.iter().map(member).collect(),
            })
            .collect())
    }

    /// Chooses the member a group uses.
    pub async fn select(group: String, member: String) -> Result<(), String> {
        attempt(move || kernel::api()?.select(&group, &member)).await
    }

    /// Tests the delay of a group's members, or of every node; `groups` has the results as they come.
    pub async fn test(group: Option<String>) -> Result<(), String> {
        attempt(move || kernel::test(group.as_deref())).await
    }
}

/// A line of the kernel's log.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct LogLine {
    /// `HH:MM:SS`, or empty.
    pub time: String,
    /// `INFO`, `WARN`, `ERROR` and so on, or empty.
    pub level: String,
    /// What happened.
    pub message: String,
}

/// A routing rule.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Rule {
    /// Names it for a change, while the rules stay as they were listed.
    pub key: String,
    /// What it matches, in words.
    pub condition: String,
    /// A group, `DIRECT` or `REJECT`.
    pub target: String,
}

/// The rules, first match first. A change is checked, and undone when the kernel refuses it.
#[module]
pub struct Rules;

#[module]
impl Rules {
    /// All that send traffic somewhere.
    pub async fn list() -> Result<Vec<Rule>, String> {
        let rules = in_dir(|dir| Ok(core_lib::rules::list(&kernel::load_template(dir)?))).await?;
        Ok(rules.into_iter().map(|r| Rule { key: r.key, condition: r.condition, target: r.target }).collect())
    }

    /// What a rule can send traffic to.
    pub async fn targets() -> Result<Vec<String>, String> {
        in_dir(|dir| Ok(core_lib::rules::targets(&kernel::load_template(dir)?))).await
    }

    /// Adds one before all others. `kind` is `domain_suffix`, `process_name` or `ip_cidr`.
    pub async fn add(kind: String, value: String, target: String) -> Result<(), String> {
        in_dir(move |dir| rules::change(dir, |t| core_lib::rules::add(t, &kind, &value, &target))).await
    }

    /// Sends what a rule matches somewhere else.
    pub async fn set_target(key: String, target: String) -> Result<(), String> {
        in_dir(move |dir| rules::change(dir, |t| core_lib::rules::set_target(t, &key, &target))).await
    }

    /// Removes one.
    pub async fn remove(key: String) -> Result<(), String> {
        in_dir(move |dir| rules::change(dir, |t| core_lib::rules::remove(t, &key))).await
    }
}

/// The app's settings.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct SettingsState {
    /// Whether the kernel takes the whole system's traffic.
    pub tun: bool,
    /// Whether the kernel starts with the app.
    pub auto_start: bool,
    /// Whether the kernel may run as root, which a TUN needs.
    pub authorized: bool,
}

/// The app's settings. The kernel follows them when it starts.
#[module]
pub struct Settings;

#[module]
impl Settings {
    /// What they are now.
    pub async fn get() -> Result<SettingsState, String> {
        in_dir(|dir| {
            let settings = settings::load(dir)?;
            Ok(SettingsState {
                tun: settings.tun,
                auto_start: settings.auto_start,
                authorized: settings::is_authorized(dir),
            })
        })
        .await
    }

    /// Turns the TUN on or off.
    pub async fn set_tun(on: bool) -> Result<(), String> {
        in_dir(move |dir| settings::change(dir, |s| s.tun = on)).await
    }

    /// Starts the kernel with the app, or not.
    pub async fn set_auto_start(on: bool) -> Result<(), String> {
        in_dir(move |dir| settings::change(dir, |s| s.auto_start = on)).await
    }

    /// Asks for an administrator's password, in the system's own dialog, to let the kernel run as root.
    pub async fn authorize() -> Result<(), String> {
        in_dir(settings::authorize).await
    }
}

/// The user's subscriptions. A change reaches a running kernel before the call resolves.
#[module]
pub struct Subscriptions;

#[module]
impl Subscriptions {
    /// All of them, in the order they were added.
    pub async fn list() -> Result<Vec<Subscription>, String> {
        let subscriptions = in_dir(subscriptions::load).await?;
        let skipped = kernel::skipped();
        Ok(subscriptions.into_iter().map(|s| describe(s, &skipped)).collect())
    }

    /// Adds one and downloads it.
    pub async fn add(name: String, url: String) -> Result<(), String> {
        in_dir(move |dir| {
            let id = subscriptions::change(dir, |store| Ok(store.add(&name, url.trim())?.id.clone()))?;
            subscriptions::update(dir, |s| s.id == id)?;
            kernel::apply(dir)
        })
        .await
    }

    /// Removes one with its nodes.
    pub async fn remove(id: String) -> Result<(), String> {
        in_dir(move |dir| {
            subscriptions::change(dir, |store| {
                store.subscriptions.retain(|s| s.id != id);
                Ok(())
            })?;
            kernel::apply(dir)
        })
        .await
    }

    /// Puts its nodes in the groups, or takes them out.
    pub async fn set_enabled(id: String, enabled: bool) -> Result<(), String> {
        in_dir(move |dir| {
            subscriptions::edit(dir, &id, |s| s.enabled = enabled)?;
            kernel::apply(dir)
        })
        .await
    }

    /// Sets the minutes between updates; `null` for by hand only.
    pub async fn set_interval(id: String, minutes: Option<u32>) -> Result<(), String> {
        in_dir(move |dir| subscriptions::edit(dir, &id, |s| s.interval = minutes.map(u64::from))).await
    }

    /// Downloads one now. A failed download is in its `error`.
    pub async fn update(id: String) -> Result<(), String> {
        in_dir(move |dir| {
            subscriptions::update(dir, |s| s.id == id)?;
            kernel::apply(dir)
        })
        .await
    }

    /// Downloads those whose interval is over; whether there were any.
    pub async fn update_due() -> Result<bool, String> {
        in_dir(|dir| {
            let any = subscriptions::update(dir, |s| s.is_due())?;
            if any {
                kernel::apply(dir)?;
            }
            Ok(any)
        })
        .await
    }
}

fn describe(s: core_lib::subscription::Subscription, skipped: &[core_lib::config::Skipped]) -> Subscription {
    let millis = |seconds: u64| seconds as f64 * 1000.0;
    let host = s.url.split('/').nth(2).unwrap_or_default().rsplit('@').next().unwrap_or_default();
    let nodes = s.nodes.into_iter().map(|n| {
        let tag = format!("{} / {}", s.name, n.name);
        let refused = skipped.iter().find(|k| k.tag == tag).map(|k| k.reason.clone());
        Node { name: n.name, protocol: n.protocol, issue: n.outbound.err().or(refused) }
    });
    Subscription {
        nodes: nodes.collect(),
        host: host.to_owned(),
        enabled: s.enabled,
        interval: s.interval.map(|m| m as u32),
        updated: s.updated.map(millis),
        error: s.error,
        used: s.usage.as_ref().map(|u| (u.upload + u.download) as f64),
        total: s.usage.as_ref().and_then(|u| u.total).map(|n| n as f64),
        expire: s.usage.as_ref().and_then(|u| u.expire).map(millis),
        name: s.name,
        id: s.id,
    }
}

async fn in_dir<R: Send + 'static>(
    f: impl FnOnce(&Path) -> anyhow::Result<R> + Send + 'static,
) -> Result<R, String> {
    let dir: PathBuf = nsh_core::data_dir().ok_or("没有数据目录")?;
    attempt(move || f(&dir)).await
}

async fn attempt<R: Send + 'static>(f: impl FnOnce() -> anyhow::Result<R> + Send + 'static) -> Result<R, String> {
    run(f).await?.map_err(|e| format!("{e:#}"))
}

async fn run<R: Send + 'static>(f: impl FnOnce() -> R + Send + 'static) -> Result<R, String> {
    blocking(f).await.map_err(|e| e.to_string())
}
