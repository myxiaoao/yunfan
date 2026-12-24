//! What the TSX imports from `app-native`: the kernel and the subscriptions.

mod backups;
mod groups;
mod kernel;
mod rule_sets;
mod rules;
mod settings;
mod subscriptions;
mod updates;

use anyhow::Context as _;
use nsh_core::prelude::*;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[native_module("app-native")]
fn native(registry: &mut Registry) {
    registry.module::<Kernel>().module::<Subscriptions>().module::<Settings>();
    registry.module::<Rules>().module::<Updates>().module::<Backups>();
    registry.module::<RuleSets>().module::<Policies>();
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
    /// Whether its nodes were put in by hand, so there is nothing to download.
    pub manual: bool,
    /// Whether its nodes are in the groups.
    pub enabled: bool,
    /// Minutes between updates; `null` updates by hand only.
    pub interval: Option<u32>,
    /// Unix milliseconds of the last success.
    pub updated: Option<f64>,
    /// Why the last update failed; the nodes are then older.
    pub error: Option<String>,
    /// Failed downloads since the last success.
    pub failures: u32,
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
        if let Some(dir) = nsh_core::data_dir() {
            settings::release_proxy(&dir);
        }
        kernel::terminate();
    }

    /// Rejects with the reason when it ended by itself. Gives `null` when it cannot be read now, and
    /// lists the connections with `connections`. Those that ended between two calls go to `closed`.
    pub async fn poll(connections: bool) -> Result<Option<Snapshot>, String> {
        let dir: PathBuf = nsh_core::data_dir().ok_or("没有数据目录")?;
        let snapshot = run(move || kernel::poll(&dir)).await??;
        Ok(snapshot.map(|s| Snapshot {
            upload: s.upload_total as f64,
            download: s.download_total as f64,
            upload_rate: s.upload_rate as f64,
            download_rate: s.download_rate as f64,
            connections: s.connections.into_iter().filter(|_| connections).map(connection).collect(),
        }))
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
    pub async fn failing_nodes() -> Result<Option<Vec<String>>, String> {
        in_dir(kernel::failing_nodes).await
    }

    /// The automatic group that can take over from a node, when there is one.
    pub async fn substitute(node: String) -> Result<Option<String>, String> {
        in_dir(move |dir| Ok(kernel::substitutes(dir, &node)?.into_iter().next().map(|(_, automatic)| automatic))).await
    }

    /// Lets automatic groups take over from a node.
    pub async fn leave(node: String) -> Result<(), String> {
        in_dir(move |dir| kernel::leave(dir, &node)).await
    }

    /// `rule`, `global` or `direct`.
    pub async fn mode() -> Result<String, String> {
        attempt(|| kernel::api()?.mode()).await
    }

    /// Switches the mode, and closes the connections made under the one before.
    pub async fn set_mode(mode: String) -> Result<(), String> {
        attempt(move || {
            let api = kernel::api()?;
            api.set_mode(&mode)?;
            api.close(None)
        })
        .await
    }

    /// Closes one connection, or all without an `id`.
    pub async fn close(id: Option<String>) -> Result<(), String> {
        attempt(move || kernel::api()?.close(id.as_deref())).await
    }

    /// The last lines of its log, oldest first.
    pub async fn logs() -> Result<Vec<LogLine>, String> {
        Ok(in_dir(|dir| core_lib::log::tail(dir, LOG_LINES)).await?.into_iter().map(log_line).collect())
    }

    /// The last warnings and errors, those of the weeks before included, oldest first.
    pub async fn problems() -> Result<Vec<LogLine>, String> {
        Ok(in_dir(|dir| core_lib::log::problems(dir, LOG_LINES)).await?.into_iter().map(log_line).collect())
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
        in_dir(move |dir| kernel::test(dir, group.as_deref())).await
    }
}

const LOG_LINES: usize = 1000;

fn log_line(l: core_lib::log::Line) -> LogLine {
    LogLine { date: l.date, time: l.time, level: l.level, message: l.message }
}

fn connection(c: core_lib::api::Connection) -> Connection {
    Connection {
        id: c.id,
        host: c.host,
        process: c.process,
        process_path: c.process_path,
        chain: c.chain,
        rule: core_lib::rules::explain(&c.rule),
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

/// A line of the kernel's log.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct LogLine {
    /// `YYYY-MM-DD`, or empty.
    pub date: String,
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
    /// The kind of what it matches, in a word.
    pub label: String,
    /// What it matches; empty for the last rule, which takes the rest.
    pub value: String,
    /// A group, `DIRECT` or `REJECT`.
    pub target: String,
    /// What the user wrote about it, or empty.
    pub note: String,
    /// The group of rules it is shown in, or empty.
    pub group: String,
    /// What `edit` can change besides the note, or `null` for a rule with more to it.
    pub simple: Option<Condition>,
}

/// Rules shown together under a title.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct RuleGroup {
    /// Its title, which no other group has.
    pub name: String,
    /// What the user wrote about it, or empty.
    pub detail: String,
}

/// What a plain rule matches.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Condition {
    /// `domain_suffix`, `domain`, `domain_keyword`, `process_name`, `ip_cidr`, `port` or `rule_set`.
    pub kind: String,
    /// The domain, the program, the network, the port or range of ports, or the name of the set.
    pub value: String,
}

/// Where an address goes.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Way {
    /// What the rule it met matches, in words.
    pub condition: String,
    /// The rule's target, then what that leads to, down to the node.
    pub path: Vec<String>,
}

/// The rules, first match first. A change is checked, and undone when the kernel refuses it.
#[module]
pub struct Rules;

#[module]
impl Rules {
    /// All that send traffic somewhere.
    pub async fn list() -> Result<Vec<Rule>, String> {
        let rules = in_dir(|dir| Ok(core_lib::rules::list(&kernel::load_template(dir)?))).await?;
        let simple = |s: Option<(String, String)>| s.map(|(kind, value)| Condition { kind, value });
        let rule = |r: core_lib::rules::Rule| Rule {
            key: r.key,
            label: r.label,
            value: r.value,
            target: r.target,
            note: r.note,
            group: r.group,
            simple: simple(r.simple),
        };
        Ok(rules.into_iter().map(rule).collect())
    }

    /// What a rule can send traffic to.
    pub async fn targets() -> Result<Vec<String>, String> {
        in_dir(|dir| Ok(core_lib::rules::targets(&kernel::load_template(dir)?))).await
    }

    /// The groups, in the order of their rules.
    pub async fn groups() -> Result<Vec<RuleGroup>, String> {
        let groups = in_dir(|dir| Ok(core_lib::rule_groups::list(&kernel::load_template(dir)?))).await?;
        Ok(groups.into_iter().map(|g| RuleGroup { name: g.name, detail: g.detail }).collect())
    }

    /// Adds one before the others of `group`, or before all without one.
    pub async fn add(condition: Condition, target: String, note: String, group: String) -> Result<(), String> {
        let c = condition;
        in_dir(move |dir| rules::change(dir, |t| core_lib::rules::add(t, &c.kind, &c.value, &target, &note, &group)))
            .await
    }

    /// Sends what a rule matches somewhere else.
    pub async fn set_target(key: String, target: String) -> Result<(), String> {
        in_dir(move |dir| rules::change(dir, |t| core_lib::rules::set_target(t, &key, &target))).await
    }

    /// Changes the note of one, and with `condition` what a plain one matches.
    pub async fn edit(key: String, condition: Option<Condition>, note: String) -> Result<(), String> {
        in_dir(move |dir| {
            let matching = condition.as_ref().map(|c| (c.kind.as_str(), c.value.as_str()));
            rules::change(dir, |t| core_lib::rules::edit(t, &key, matching, &note))
        })
        .await
    }

    /// Puts one at the end of a group, or starts a group of that name with it.
    pub async fn assign(key: String, group: String) -> Result<(), String> {
        in_dir(move |dir| rules::change(dir, |t| core_lib::rule_groups::assign(t, &key, &group))).await
    }

    /// Changes a group's name and what is said about it.
    pub async fn edit_group(name: String, new_name: String, detail: String) -> Result<(), String> {
        in_dir(move |dir| rules::change(dir, |t| core_lib::rule_groups::edit(t, &name, &new_name, &detail))).await
    }

    /// Moves a group past the one before it, or after it when not `up`.
    pub async fn shift_group(name: String, up: bool) -> Result<(), String> {
        in_dir(move |dir| rules::change(dir, |t| core_lib::rule_groups::shift(t, &name, up))).await
    }

    /// Moves one before another, or behind all others without `before`.
    pub async fn move_before(key: String, before: Option<String>) -> Result<(), String> {
        in_dir(move |dir| rules::change(dir, |t| core_lib::rules::move_before(t, &key, before.as_deref()))).await
    }

    /// Removes one.
    pub async fn remove(key: String) -> Result<(), String> {
        in_dir(move |dir| rules::change(dir, |t| core_lib::rules::remove(t, &key))).await
    }

    /// Puts back one that was removed, by the key it had.
    pub async fn put_back(key: String) -> Result<(), String> {
        in_dir(move |dir| rules::change(dir, |t| core_lib::rules::put_back(t, &key))).await
    }

    /// Asks the running kernel where a domain or an address goes.
    pub async fn lookup(text: String) -> Result<Way, String> {
        let (condition, path) = in_dir(move |dir| kernel::lookup(dir, &text)).await?;
        Ok(Way { condition, path })
    }
}

/// A copy of the rules, the groups, the subscriptions and the settings.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct BackupEntry {
    /// Unix milliseconds, which also name it.
    pub time: f64,
    /// How many rules it has.
    pub rules: u32,
    /// How many subscriptions it has.
    pub subscriptions: u32,
}

/// Copies of the rules, the groups, the subscriptions and the settings. One is made before each change.
#[module]
pub struct Backups;

#[module]
impl Backups {
    /// Those kept, newest first.
    pub async fn list() -> Result<Vec<BackupEntry>, String> {
        let entries = in_dir(|dir| Ok(core_lib::backup::list(dir))).await?;
        let entry = |e: core_lib::backup::Entry| BackupEntry {
            time: e.time as f64,
            rules: e.rules as u32,
            subscriptions: e.subscriptions as u32,
        };
        Ok(entries.into_iter().map(entry).collect())
    }

    /// Goes back to one. What there is now is kept as a backup itself.
    pub async fn restore(time: f64) -> Result<(), String> {
        in_dir(move |dir| rules::restore(dir, &core_lib::backup::load(dir, time as u64)?)).await
    }

    /// Writes what there is now to a file.
    pub async fn export_to(path: String) -> Result<(), String> {
        in_dir(move |dir| backups::current(dir)?.write(Path::new(&path))).await
    }

    /// Restores from such a file.
    pub async fn import_from(path: String) -> Result<(), String> {
        in_dir(move |dir| rules::restore(dir, &core_lib::backup::Backup::read(Path::new(&path))?)).await
    }
}

/// A list of domains or addresses that rules name.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct RuleSet {
    /// The name rules use.
    pub name: String,
    /// Where it is downloaded from; `null` for one that is part of the rules.
    pub url: Option<String>,
    /// Unix milliseconds of the last success.
    pub updated: Option<f64>,
    /// Why the last download failed; the one before is then still in use.
    pub error: Option<String>,
    /// Failed downloads since the last success.
    pub failures: u32,
}

/// The rule sets. They are downloaded through the running kernel, which uses them at once.
#[module]
pub struct RuleSets;

#[module]
impl RuleSets {
    /// All of them, in the order of the config.
    pub async fn list() -> Result<Vec<RuleSet>, String> {
        let set = |s: core_lib::rule_sets::RuleSet| RuleSet {
            name: s.name,
            url: s.url,
            updated: s.state.updated.map(|t| t as f64 * 1000.0),
            error: s.state.error,
            failures: s.state.failures,
        };
        Ok(in_dir(rule_sets::list).await?.into_iter().map(set).collect())
    }

    /// Downloads one now, or all without a name. Failures are in their `error`.
    pub async fn update(name: Option<String>) -> Result<(), String> {
        in_dir(move |dir| rule_sets::update(dir, |s| s.url.is_some() && name.as_ref().is_none_or(|n| s.name == *n)))
            .await
            .map(drop)
    }

    /// Downloads those whose time has come; whether there were any.
    pub async fn update_due() -> Result<bool, String> {
        in_dir(|dir| {
            let minutes = settings::load(dir)?.rule_set_minutes;
            rule_sets::update(dir, |s| s.is_due(minutes))
        })
        .await
    }
}

/// Which nodes a policy group holds.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct NodeFilter {
    /// A regular expression for their names, or empty for all.
    pub pattern: String,
    /// The names of their subscriptions, or empty for all.
    pub subscriptions: Vec<String>,
}

/// What a policy group is made of.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Policy {
    /// Its name.
    pub name: String,
    /// Whether the kernel chooses the fastest member, rather than the user.
    pub automatic: bool,
    /// Other groups and `DIRECT`, which come before the nodes.
    pub members: Vec<String>,
    /// The nodes it holds, or `null` for none.
    pub nodes: Option<NodeFilter>,
}

fn nodes(filter: NodeFilter) -> core_lib::groups::Nodes {
    core_lib::groups::Nodes { filter: filter.pattern.trim().to_owned(), subscriptions: filter.subscriptions }
}

/// How the policy groups are made. A change is checked, and undone when the kernel refuses it.
#[module]
pub struct Policies;

#[module]
impl Policies {
    /// All groups, in their order.
    pub async fn list() -> Result<Vec<Policy>, String> {
        let policy = |g: core_lib::groups::Group| Policy {
            name: g.name,
            automatic: g.automatic,
            members: g.members,
            nodes: g.nodes.map(|n| NodeFilter { pattern: n.filter, subscriptions: n.subscriptions }),
        };
        let groups = in_dir(|dir| Ok(core_lib::groups::list(&kernel::load_template(dir)?))).await?;
        Ok(groups.into_iter().map(policy).collect())
    }

    /// Puts one in the place of that named `old`, or adds it without `old`. Rules and groups that
    /// used the old name use the new one.
    pub async fn save(old: Option<String>, policy: Policy) -> Result<(), String> {
        let group = core_lib::groups::Group {
            name: policy.name,
            automatic: policy.automatic,
            members: policy.members,
            nodes: policy.nodes.map(nodes),
        };
        in_dir(move |dir| groups::save(dir, old.as_deref(), &group)).await
    }

    /// Removes one that nothing uses.
    pub async fn remove(name: String) -> Result<(), String> {
        in_dir(move |dir| rules::change(dir, |t| core_lib::groups::remove(t, &name))).await
    }

    /// The nodes a filter picks now.
    pub async fn preview(filter: NodeFilter) -> Result<Vec<String>, String> {
        in_dir(move |dir| core_lib::groups::preview(&subscriptions::load(dir)?, &nodes(filter))).await
    }
}

/// How the delay of nodes is tested.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct DelayTest {
    /// What is asked for.
    pub url: String,
    /// Seconds between the tests of the automatic groups.
    pub interval: u32,
    /// Milliseconds another node must be faster by before an automatic group changes to it.
    pub tolerance: u32,
}

/// What the settings page changes of the kernel's config.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct KernelOptions {
    /// Resolves what goes out directly: `https://223.5.5.5/dns-query` or an address alone.
    pub direct_dns: String,
    /// Resolves the rest, when the template has such a server.
    pub proxy_dns: Option<String>,
    /// Domains that get real addresses under a TUN.
    pub real_ip: Vec<String>,
    /// Whether the kernel looks into connections for their domain.
    pub sniff: bool,
    /// `system`, `gvisor` or `mixed`; absent when the template has no TUN.
    pub tun_stack: Option<String>,
    /// The TUN's packet size.
    pub tun_mtu: Option<u32>,
    /// Whether the TUN keeps to strict routing.
    pub tun_strict_route: Option<bool>,
    /// Networks the TUN leaves alone.
    pub tun_exclude: Option<Vec<String>>,
}

/// The kernel's version and the latest one.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct UpdateState {
    /// The version in use.
    pub installed: String,
    /// The latest stable release.
    pub latest: String,
    /// Whether the latest is newer.
    pub newer: bool,
}

/// Updates of the kernel.
#[module]
pub struct Updates;

#[module]
impl Updates {
    /// The version in use.
    pub async fn installed() -> Result<String, String> {
        in_dir(|dir| core_lib::update::installed(&kernel::binary(dir))).await
    }

    /// Asks GitHub for the latest release.
    pub async fn check() -> Result<UpdateState, String> {
        in_dir(|dir| {
            let installed = core_lib::update::installed(&kernel::binary(dir))?;
            let latest = core_lib::update::latest()?.version;
            Ok(UpdateState { newer: core_lib::update::is_newer(&latest, &installed), installed, latest })
        })
        .await
    }

    /// Downloads and installs the latest release, asking for the password when the kernel runs as root.
    pub async fn install() -> Result<(), String> {
        in_dir(updates::install).await
    }
}

/// The app's settings.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct SettingsState {
    /// Whether the kernel takes the whole system's traffic.
    pub tun: bool,
    /// Whether the kernel starts with the app.
    pub auto_start: bool,
    /// Whether the tray shows the speed.
    pub tray_speed: bool,
    /// Whether the system's proxy is set to the kernel while it runs.
    pub system_proxy: bool,
    /// Hosts that programs reach without the system proxy.
    pub bypass: Vec<String>,
    /// A font family, or empty for the system's.
    pub font: String,
    /// `system`, `light` or `dark`.
    pub appearance: String,
    /// The port programs connect to, when the config has one.
    pub port: Option<u32>,
    /// Minutes between the downloads of the rule sets; `null` downloads by hand only.
    pub rule_set_minutes: Option<u32>,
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
                tray_speed: settings.tray_speed,
                system_proxy: settings.system_proxy,
                bypass: settings.bypass,
                font: settings.font,
                appearance: settings.appearance,
                port: kernel::port(dir).ok().map(u32::from),
                rule_set_minutes: settings.rule_set_minutes.map(|m| m as u32),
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

    /// Shows the speed in the tray, or not.
    pub async fn set_tray_speed(on: bool) -> Result<(), String> {
        in_dir(move |dir| settings::change(dir, |s| s.tray_speed = on)).await
    }

    /// Sets the system's proxy while the kernel runs, or not. `sync_proxy` puts it to use.
    pub async fn set_system_proxy(on: bool) -> Result<(), String> {
        in_dir(move |dir| settings::change(dir, |s| s.system_proxy = on)).await
    }

    /// Sets the hosts that go around the system proxy. `sync_proxy` puts them to use.
    pub async fn set_bypass(hosts: Vec<String>) -> Result<(), String> {
        in_dir(move |dir| settings::change(dir, |s| s.bypass = hosts)).await
    }

    /// Makes the system's proxy follow the setting and whether the kernel runs.
    pub async fn sync_proxy() -> Result<(), String> {
        in_dir(settings::sync_proxy).await
    }

    /// Sets the font family; empty for the system's.
    pub async fn set_font(family: String) -> Result<(), String> {
        in_dir(move |dir| settings::change(dir, |s| s.font = family)).await
    }

    /// Shows the app light or dark, or as the system is.
    pub async fn set_appearance(appearance: String) -> Result<(), String> {
        in_dir(move |dir| settings::change(dir, |s| s.appearance = appearance)).await
    }

    /// Sets the port programs connect to. `sync_proxy` lets the system's proxy follow.
    pub async fn set_port(port: u32) -> Result<(), String> {
        in_dir(move |dir| {
            let port = u16::try_from(port).ok().context("端口应在 1024 到 65535 之间")?;
            kernel::check_port(dir, port)?;
            rules::change(dir, |t| core_lib::options::set_port(t, port))
        })
        .await
    }

    /// Sets the minutes between the downloads of the rule sets; `null` for by hand only.
    pub async fn set_rule_set_minutes(minutes: Option<u32>) -> Result<(), String> {
        in_dir(move |dir| settings::change(dir, |s| s.rule_set_minutes = minutes.map(u64::from))).await
    }

    /// How the delay of nodes is tested.
    pub async fn delay_test() -> Result<DelayTest, String> {
        let test = in_dir(|dir| Ok(core_lib::options::read_test(&kernel::load_template(dir)?))).await?;
        Ok(DelayTest { url: test.url, interval: test.interval as u32, tolerance: test.tolerance as u32 })
    }

    /// Changes how the delay of nodes is tested.
    pub async fn set_delay_test(test: DelayTest) -> Result<(), String> {
        let test =
            core_lib::options::Test { url: test.url, interval: test.interval.into(), tolerance: test.tolerance.into() };
        in_dir(move |dir| rules::change(dir, |t| core_lib::options::write_test(t, &test))).await
    }

    /// The font families of this Mac, sorted.
    pub async fn fonts() -> Result<Vec<String>, String> {
        run(|| {
            let names = core_text::font_manager::copy_available_font_family_names();
            // Names with a dot in front are the system's own.
            let mut names: Vec<String> = names.iter().map(|n| n.to_string()).filter(|n| !n.starts_with('.')).collect();
            names.sort_by_key(|n| n.to_lowercase());
            names
        })
        .await
    }

    /// What can be changed of the kernel's config.
    pub async fn options() -> Result<KernelOptions, String> {
        let o = in_dir(|dir| core_lib::options::read(&kernel::load_template(dir)?)).await?;
        let tun = o.tun.as_ref();
        Ok(KernelOptions {
            direct_dns: o.direct_dns,
            proxy_dns: o.proxy_dns,
            real_ip: o.real_ip,
            sniff: o.sniff,
            tun_stack: tun.map(|t| t.stack.clone()),
            tun_mtu: tun.map(|t| t.mtu),
            tun_strict_route: tun.map(|t| t.strict_route),
            tun_exclude: tun.map(|t| t.exclude.clone()),
        })
    }

    /// Changes them. A config the kernel refuses is undone.
    pub async fn set_options(options: KernelOptions) -> Result<(), String> {
        let o = options;
        let tun = o.tun_stack.map(|stack| core_lib::options::Tun {
            stack,
            mtu: o.tun_mtu.unwrap_or(1500),
            strict_route: o.tun_strict_route.unwrap_or(true),
            exclude: o.tun_exclude.unwrap_or_default(),
        });
        let wanted = core_lib::options::Options {
            direct_dns: o.direct_dns,
            proxy_dns: o.proxy_dns,
            real_ip: o.real_ip,
            sniff: o.sniff,
            tun,
        };
        in_dir(move |dir| rules::change(dir, |t| core_lib::options::write(t, &wanted))).await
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
            backups::keep(dir)?;
            let id = subscriptions::change(dir, |store| Ok(store.add(&name, url.trim())?.id.clone()))?;
            subscriptions::update(dir, |s| s.id == id)?;
            kernel::apply(dir)
        })
        .await
    }

    /// Adds nodes from share links, one to a line, that no address gives.
    pub async fn add_manual(name: String, links: String) -> Result<(), String> {
        change_nodes(move |store| store.add_manual(&name, &links)).await
    }

    /// Adds more nodes to those put in by hand.
    pub async fn add_nodes(id: String, links: String) -> Result<(), String> {
        change_nodes(move |store| store.add_nodes(&id, &links)).await
    }

    /// Removes the node at `index` of those put in by hand, whose name is `name`.
    pub async fn remove_node(id: String, index: u32, name: String) -> Result<(), String> {
        change_nodes(move |store| store.remove_node(&id, index as usize, &name)).await
    }

    /// Changes the name, and with `url` the address, which is then downloaded.
    pub async fn edit(id: String, name: String, url: Option<String>) -> Result<(), String> {
        in_dir(move |dir| {
            let url = url.as_deref().map(str::trim).filter(|u| !u.is_empty());
            backups::keep(dir)?;
            let (old, new) = subscriptions::change(dir, |store| {
                let name_of = |store: &core_lib::subscription::Store| {
                    store.subscriptions.iter().find(|s| s.id == id).map(|s| s.name.clone()).unwrap_or_default()
                };
                let old = name_of(store);
                store.edit(&id, &name, url)?;
                Ok((old, name_of(store)))
            })?;
            if old != new {
                rules::follow_subscription(dir, &old, &new)?;
                kernel::apply_renamed(dir, &old, &new)?;
            }
            if url.is_some() {
                subscriptions::update(dir, |s| s.id == id)?;
                kernel::apply(dir)?;
            }
            Ok(())
        })
        .await
    }

    /// Removes one with its nodes.
    pub async fn remove(id: String) -> Result<(), String> {
        in_dir(move |dir| {
            backups::keep(dir)?;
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

/// Changes nodes put in by hand, and puts them to use.
async fn change_nodes(
    f: impl FnOnce(&mut core_lib::subscription::Store) -> anyhow::Result<()> + Send + 'static,
) -> Result<(), String> {
    in_dir(move |dir| {
        backups::keep(dir)?;
        subscriptions::change(dir, f)?;
        kernel::apply(dir)
    })
    .await
}

fn describe(s: core_lib::subscription::Subscription, skipped: &[core_lib::config::Skipped]) -> Subscription {
    let millis = |seconds: u64| seconds as f64 * 1000.0;
    let host = s.url.split('/').nth(2).unwrap_or_default().rsplit('@').next().unwrap_or_default();
    let manual = s.is_manual();
    let nodes = s.nodes.into_iter().map(|n| {
        let tag = format!("{}{}", core_lib::config::tag_prefix(&s.name), n.name);
        let refused = skipped.iter().find(|k| k.tag == tag).map(|k| k.reason.clone());
        Node { name: n.name, protocol: n.protocol, issue: n.outbound.err().or(refused) }
    });
    Subscription {
        nodes: nodes.collect(),
        host: host.to_owned(),
        manual,
        failures: s.failures,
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

async fn in_dir<R: Send + 'static>(f: impl FnOnce(&Path) -> anyhow::Result<R> + Send + 'static) -> Result<R, String> {
    let dir: PathBuf = nsh_core::data_dir().ok_or("没有数据目录")?;
    attempt(move || f(&dir)).await
}

async fn attempt<R: Send + 'static>(f: impl FnOnce() -> anyhow::Result<R> + Send + 'static) -> Result<R, String> {
    run(f).await?.map_err(|e| format!("{e:#}"))
}

async fn run<R: Send + 'static>(f: impl FnOnce() -> R + Send + 'static) -> Result<R, String> {
    blocking(f).await.map_err(|e| e.to_string())
}
