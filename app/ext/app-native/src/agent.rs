//! Answers what other programs ask of the app, as far as the user allows.

use crate::kernel::{self, lock};
use crate::{journal, records, rules, services, settings};
use anyhow::{Context, anyhow, bail};
use core_lib::agent::{self, SOCKET};
use core_lib::api::{Group, Monitor, path};
use core_lib::changes::{self, Change};
use core_lib::health::verdict;
use core_lib::log::Search;
use core_lib::rule_sets;
use core_lib::tr;
use core_lib::traffic::{Moved, date};
use serde_json::{Value, json};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// A program that connects and says nothing is not waited for.
const PATIENCE: Duration = Duration::from_secs(5);
const LIMIT: u64 = 50;

/// What was changed for others since the window asked last, in words.
static DONE: Mutex<Vec<String>> = Mutex::new(vec![]);

pub fn done() -> Vec<String> {
    std::mem::take(&mut lock(&DONE))
}

/// Listens until the app ends. Only programs of the same user can connect.
pub fn listen(dir: &Path) -> anyhow::Result<()> {
    std::fs::create_dir_all(dir)?;
    let socket = dir.join(SOCKET);
    // One is left by an app that was killed.
    let _ = std::fs::remove_file(&socket);
    let listener = UnixListener::bind(&socket)?;
    std::fs::set_permissions(&socket, PermissionsExt::from_mode(0o600))?;
    let dir = dir.to_owned();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let dir = dir.clone();
            std::thread::spawn(move || {
                let access = settings::load(&dir).map(|s| s.agent).unwrap_or_default();
                let _ = stream.set_read_timeout(Some(PATIENCE));
                // One that left does not hear the answer.
                let _ = agent::answer(stream, access, |tool, arguments| act(&dir, tool, arguments));
            });
        }
    });
    Ok(())
}

fn act(dir: &Path, tool: &str, arguments: &Value) -> anyhow::Result<Value> {
    let text = |name: &str| arguments[name].as_str().unwrap_or_default().trim().to_owned();
    let number = |name: &str, usual: u64| arguments[name].as_u64().unwrap_or(usual);
    let is_dry = arguments["dry_run"] == true;
    match tool {
        "status" => status(dir),
        "nodes" => nodes(),
        "test_delays" => {
            let group = text("group");
            kernel::test(dir, Some(group.as_str()).filter(|g| !g.is_empty()))?;
            nodes()
        }
        "lookup" => {
            let (condition, path) = kernel::lookup(dir, &text("address"))?;
            Ok(json!({ "rule": condition, "path": path }))
        }
        "rules" => list_rules(dir, &text("search")),
        "rule_sets" => list_sets(dir, &text("address")),
        "usage" => usage(dir, number("days", 2), &text("search"), number("limit", 100) as usize),
        "compare" => compare(dir, &text("address")),
        "edit_rules" => propose(dir, &arguments["changes"], &text("reason"), is_dry),
        "proposal" => Ok(lock(&PROPOSAL).as_ref().map_or(Value::Null, Proposal::told)),
        "connections" => connections(&text("search"), number("limit", LIMIT) as usize),
        "traffic" => Ok(traffic(dir, number("days", 1) as u32)),
        "problems" => {
            let lines = core_lib::log::problems(dir, &Search::new(&text("search")), number("limit", LIMIT) as usize)?;
            Ok(lines.into_iter().map(|l| format!("{} {} {} {}", l.date, l.time, l.level, l.message)).collect())
        }
        "check_network" => check_network(dir),
        "services" => Ok(serde_json::to_value(services::found(dir))?),
        "check_services" => {
            services::check(dir)?;
            Ok(serde_json::to_value(services::found(dir))?)
        }
        "select" => select(&text("group"), &text("member"), is_dry),
        "set_mode" => set_mode(&text("mode"), is_dry),
        "add_rule" => {
            let rule = NewRule {
                kind: &text("kind"),
                value: &text("value"),
                target: &text("target"),
                note: &text("note"),
                group: &text("group"),
                minutes: arguments["minutes"].as_u64(),
            };
            add_rule(dir, &rule, is_dry)
        }
        _ => bail!(tr!("没有这个操作：{tool}", "No such operation: {tool}")),
    }
}

/// The way most traffic takes, down to the node.
fn main_path(groups: &[Group], mode: &str) -> Vec<String> {
    path(groups, &kernel::main_way(mode)).into_iter().map(str::to_owned).collect()
}

fn status(dir: &Path) -> anyhow::Result<Value> {
    let settings = settings::load(dir)?;
    let port = kernel::port(dir).ok();
    // A port's password is none of theirs, only that it has one.
    let port_of = |p: core_lib::ports::Port| json!({ "port": p.port, "outbound": p.outbound, "rules": p.rules, "note": p.note, "forwards_to": p.to, "needs_password": p.login.is_some(), "limit_mbps": p.limit });
    let ports: Vec<Value> = core_lib::ports::list(&kernel::load_template(dir)?).into_iter().map(port_of).collect();
    let Ok(api) = kernel::api() else {
        return Ok(json!({ "running": false, "tun": settings.tun, "system_proxy": settings.system_proxy }));
    };
    let (groups, mode) = (kernel::groups()?, api.mode()?);
    let path = main_path(&groups, &mode);
    let node = path.last().cloned().unwrap_or_default();
    Ok(json!({
        "running": true, "mode": mode, "node": node, "delay_ms": kernel::delay_of(&groups, &node), "path": path,
        "port": port, "ports": ports, "tun": settings.tun, "system_proxy": settings.system_proxy,
    }))
}

fn nodes() -> anyhow::Result<Value> {
    let groups = kernel::groups()?;
    let member = |m: &String| json!({ "name": m, "delay_ms": kernel::delay_of(&groups, m) });
    let group = |g: &Group| {
        let members: Vec<_> = g.members.iter().map(member).collect();
        json!({ "name": g.name, "selectable": g.selectable, "now": g.now, "members": members })
    };
    Ok(groups.iter().map(group).collect())
}

fn list_rules(dir: &Path, search: &str) -> anyhow::Result<Value> {
    let template = kernel::load_template(dir)?;
    let rules = core_lib::rules::list(&template);
    let groups = core_lib::rule_groups::list(&template);
    let is_paused = |name: &str| groups.iter().any(|g| g.name == name && !g.on);
    let rule = |r: core_lib::rules::Rule| {
        let hit = records::with(dir, |all| all.hits.of(&r.condition));
        let (kind, value) = r.simple.unzip();
        json!({
            "id": changes::id(&r.key), "text": format!("{} {}", r.label, r.value).trim(), "kind": kind, "value": value,
            "target": r.target, "note": r.note, "group": r.group, "paused": !r.on || is_paused(&r.group), "until": r.until,
            "hits": hit.count, "last_hit": (hit.count > 0).then_some(hit.last),
        })
    };
    let rules: Vec<Value> = rules.into_iter().map(rule).filter(|r| has(r, search)).collect();
    let group = |g: &core_lib::rule_groups::RuleGroup| json!({ "name": g.name, "detail": g.detail, "on": g.on });
    let groups: Vec<Value> = groups.iter().map(group).collect();
    Ok(json!({ "hits_since": records::with(dir, |all| all.hits.since), "groups": groups, "rules": rules }))
}

fn list_sets(dir: &Path, address: &str) -> anyhow::Result<Value> {
    let template = kernel::load_template(dir)?;
    let host = core_lib::rules::domain(address).to_lowercase();
    let with_it = (!host.is_empty()).then(|| rule_sets::with_host(&template, dir, &kernel::binary(dir), &host));
    let sets = rule_sets::list(&template, dir).into_iter();
    let wanted = sets.filter(|s| with_it.as_ref().is_none_or(|names| names.contains(&s.name)));
    // What follows the question mark is often a key.
    let shown = |url: String| {
        let url = url.split_once('?').map(|(url, _)| format!("{url}?…")).unwrap_or(url);
        // So is what stands before the host.
        match url.split_once("://").map(|(scheme, rest)| (scheme, rest.split_once('/').unwrap_or((rest, "")))) {
            Some((scheme, (host, path))) if host.contains('@') => {
                format!("{scheme}://…@{}/{path}", host.rsplit('@').next().unwrap_or_default())
            }
            _ => url,
        }
    };
    let set = |s: rule_sets::RuleSet| {
        json!({
            "used_by": rule_sets::uses(&template, &s.name), "name": s.name, "url": s.url.map(shown), "lines": s.text,
            "updated": s.state.updated, "error": s.state.error,
        })
    };
    Ok(wanted.map(set).collect())
}

fn usage(dir: &Path, days: u64, search: &str, limit: usize) -> anyhow::Result<Value> {
    if !settings::load(dir)?.agent_usage {
        bail!(tr!(
            "没有允许查看访问汇总。请在云帆的“设置 → 数据和工具 → 允许查看访问汇总”中开启",
            "The visit summary is not allowed. Turn it on in Yunfan under “Settings → Data & Tools → Allow the visit summary”"
        ));
    }
    let days = days.clamp(1, 7) as u32;
    let found = core_lib::usage::read(dir, &date(days - 1))?;
    let one = |u: core_lib::usage::Use| json!({ "program": u.program, "host": u.host, "way": u.way, "count": u.count });
    let uses: Vec<Value> = found.uses.into_iter().map(one).filter(|u| has(u, search)).take(limit).collect();
    Ok(json!({ "since": found.since, "connections": found.connections, "uses": uses }))
}

fn compare(dir: &Path, address: &str) -> anyhow::Result<Value> {
    let (node, direct, through) = kernel::compare(dir, address)?;
    Ok(json!({ "direct_ms": direct, "node": node, "node_ms": through }))
}

/// What an AI tool would change, until the user decides, and what became of it.
struct Proposal {
    id: u64,
    reason: String,
    changes: Vec<Change>,
    /// The changes in words.
    lines: Vec<String>,
    /// Whether all connections end for them.
    closes: bool,
    /// What the user has as they look at it. They agree to nothing else.
    seen: Value,
    state: State,
}

enum State {
    Waiting,
    Applied,
    Declined,
    Failed(String),
}

static PROPOSAL: Mutex<Option<Proposal>> = Mutex::new(None);
/// The template before the last ones that were applied, and after.
static UNDO: Mutex<Option<(Value, Value)>> = Mutex::new(None);

impl Proposal {
    fn told(&self) -> Value {
        let (state, error) = match &self.state {
            State::Waiting => ("waiting", None),
            State::Applied => ("applied", None),
            State::Declined => ("declined", None),
            State::Failed(error) => ("failed", Some(error)),
        };
        json!({ "id": self.id, "state": state, "error": error, "changes": self.lines })
    }
}

/// Works the changes out and keeps them for the user. A later one takes the place of one that waits.
fn propose(dir: &Path, wanted: &Value, reason: &str, is_dry: bool) -> anyhow::Result<Value> {
    let changes = changes::read(wanted)?;
    let seen = kernel::load_template(dir)?;
    let mut after = seen.clone();
    let lines = changes::apply(&mut after, &changes)?;
    kernel::check_rules(dir, &after)?;
    let closes = kernel::closes_connections(dir, &after)?;
    if is_dry {
        return Ok(json!({ "dry_run": true, "would": lines, "closes_connections": closes }));
    }
    static LAST: AtomicU64 = AtomicU64::new(0);
    let id = LAST.fetch_add(1, Ordering::Relaxed) + 1;
    let proposal = Proposal { id, reason: reason.to_owned(), changes, lines, closes, seen, state: State::Waiting };
    let mut reply = proposal.told();
    reply["closes_connections"] = json!(closes);
    reply["next"] = json!("The user has to agree in the Yunfan window. Tell them, and ask `proposal` later.");
    *lock(&PROPOSAL) = Some(proposal);
    Ok(reply)
}

/// The number, the reason, the changes in words, and whether they end all connections, of what waits.
pub fn waiting() -> Option<(u64, String, Vec<String>, bool)> {
    let proposal = lock(&PROPOSAL);
    let p = proposal.as_ref().filter(|p| matches!(p.state, State::Waiting))?;
    Some((p.id, p.reason.clone(), p.lines.clone(), p.closes))
}

/// Makes the changes the user saw, or lets go of them. Others may have come in their place meanwhile.
pub fn decide(dir: &Path, id: u64, agrees: bool) -> anyhow::Result<()> {
    let wanted = {
        let mut proposal = lock(&PROPOSAL);
        let p = proposal.as_mut().filter(|p| p.id == id && matches!(p.state, State::Waiting));
        let p = p.context(tr!("这份改动已经被替换或处理过了", "These changes were already replaced or handled"))?;
        if !agrees {
            p.state = State::Declined;
            return Ok(());
        }
        (p.changes.clone(), p.seen.clone())
    };
    let result = make(dir, &wanted.0, &wanted.1);
    if let Some(p) = lock(&PROPOSAL).as_mut().filter(|p| p.id == id) {
        p.state = match &result {
            Ok(()) => State::Applied,
            Err(error) => State::Failed(format!("{error:#}")),
        };
    }
    result
}

fn make(dir: &Path, wanted: &[Change], seen: &Value) -> anyhow::Result<()> {
    let is_same = |now: &Value| {
        if now == seen {
            Ok(())
        } else {
            Err(anyhow!(tr!(
                "规则在这之后改过，这份改动已失效，请让 AI 工具重新提出",
                "The rules were changed since, so these changes are void. Ask the AI tool to propose them again"
            )))
        }
    };
    let mut template = kernel::load_template(dir)?;
    is_same(&template)?;
    let before = rule_sets::list(&template, dir);
    changes::apply(&mut template, wanted)?;
    let is_new =
        |s: &rule_sets::RuleSet| s.url.is_some() && before.iter().all(|b| (&b.name, &b.url) != (&s.name, &s.url));
    let new: Vec<String> = rule_sets::list(&template, dir).into_iter().filter(is_new).map(|s| s.name).collect();
    if !new.is_empty() {
        crate::rule_sets::download(dir, &template, &new)?;
    }
    let mut kept = None;
    rules::change(dir, |t| {
        let before = t.clone();
        // A download may have taken a while.
        is_same(t)?;
        changes::apply(t, wanted)?;
        kept = Some((before, t.clone()));
        Ok(())
    })?;
    *lock(&UNDO) = kept;
    let what = tr!("应用了 AI 工具建议的 {} 处规则改动", "Applied rule changes an AI tool proposed ({})", wanted.len());
    journal::info(&what);
    lock(&DONE).push(what);
    Ok(())
}

/// Takes the last ones back, unless something else was changed since.
pub fn undo(dir: &Path) -> anyhow::Result<()> {
    let (before, after) = lock(&UNDO).clone().context(tr!("没有可以撤销的改动", "There are no changes to undo"))?;
    rules::change(dir, |t| {
        if *t != after {
            bail!(tr!(
                "之后又改过规则，不能直接撤销。可以在“设置 → 数据和工具 → 备份”中恢复",
                "The rules were changed since, so this cannot be undone directly. Restore a backup in “Settings → Data & Tools → Backups”"
            ));
        }
        *t = before;
        Ok(())
    })?;
    *lock(&UNDO) = None;
    journal::info(&tr!("撤销了 AI 工具建议的规则改动", "Undid the rule changes an AI tool proposed"));
    Ok(())
}

fn connections(search: &str, limit: usize) -> anyhow::Result<Value> {
    let snapshot = Monitor::new(kernel::api()?).poll()?;
    let connection = |c: core_lib::api::Connection| {
        // The kernel lists the node first; people read the way the traffic goes.
        let path: Vec<_> = c.chain.into_iter().rev().collect();
        json!({ "host": c.host, "program": c.process, "rule": c.rule, "path": path, "start": c.start, "upload": c.upload, "download": c.download })
    };
    Ok(snapshot.connections.into_iter().rev().map(connection).filter(|c| has(c, search)).take(limit).collect())
}

fn has(value: &Value, search: &str) -> bool {
    search.is_empty() || value.to_string().to_lowercase().contains(&search.to_lowercase())
}

fn traffic(dir: &Path, days: u32) -> Value {
    let sum = records::with(dir, |r| r.traffic.summary(&date(days.saturating_sub(1))));
    let moved = |Moved(up, down)| json!({ "upload": up, "download": down });
    let named = |all: Vec<(String, Moved)>| -> Value {
        let entry = |(name, Moved(up, down))| json!({ "name": name, "upload": up, "download": down });
        all.into_iter().take(LIMIT as usize).map(entry).collect()
    };
    json!({ "total": moved(sum.total), "days": named(sum.days), "nodes": named(sum.nodes), "programs": named(sum.programs) })
}

fn check_network(dir: &Path) -> anyhow::Result<Value> {
    let api = kernel::api()?;
    let node = main_path(&api.groups()?, &api.mode()?).pop().unwrap_or_default();
    let (local, through) = kernel::check_network(dir, &node)?;
    let quality = |q: &core_lib::delay::Quality| json!({ "asked": q.asked, "lost": q.lost, "average_ms": q.average, "jitter_ms": q.jitter });
    Ok(json!({
        "verdict": verdict(&local, through.as_ref()).name(),
        "local": quality(&local), "node": node, "through_node": through.as_ref().map(quality),
    }))
}

/// The open connections that `goes` picks.
fn count(goes: impl Fn(&core_lib::api::Connection) -> bool) -> anyhow::Result<usize> {
    Ok(Monitor::new(kernel::api()?).poll()?.connections.iter().filter(|c| goes(c)).count())
}

fn select(group: &str, member: &str, is_dry: bool) -> anyhow::Result<Value> {
    let api = kernel::api()?;
    let groups = kernel::groups()?;
    let found = groups
        .iter()
        .find(|g| g.name == group)
        .with_context(|| tr!("没有策略组「{group}」", "No policy group “{group}”"))?;
    if !found.selectable {
        bail!(tr!("「{group}」是自动选择的，不能指定", "“{group}” chooses by itself"));
    }
    if !found.members.iter().any(|m| m == member) {
        bail!(tr!(
            "「{group}」中没有「{member}」，可以用 nodes 查看完整名称",
            "“{group}” has no “{member}”. Use nodes to see full names"
        ));
    }
    let plan = Plan {
        changed: found.now != member,
        what: tr!("「{group}」切换到「{member}」", "“{group}” switched to “{member}”"),
        details: json!({
            "group": group, "from": found.now, "to": member, "path": path(&groups, member),
            // Those that already go that way by another group stay.
            "closes_connections": if found.now == member { 0 } else { count(|c| c.chain.iter().any(|g| g == group))? },
        }),
    };
    plan.carry_out(is_dry, || api.select(group, member))
}

fn set_mode(mode: &str, is_dry: bool) -> anyhow::Result<Value> {
    if !["rule", "global", "direct"].contains(&mode) {
        bail!(tr!("模式只能是 rule、global 或 direct", "The mode must be rule, global or direct"));
    }
    let api = kernel::api()?;
    let (groups, from) = (kernel::groups()?, api.mode()?);
    let plan = Plan {
        changed: from != mode,
        what: tr!("模式改为 {mode}", "Mode changed to {mode}"),
        details: json!({
            "from": from, "to": mode, "path": main_path(&groups, mode),
            "closes_connections": if from == mode { 0 } else { count(|_| true)? },
        }),
    };
    plan.carry_out(is_dry, || kernel::set_mode(mode))
}

struct NewRule<'a> {
    kind: &'a str,
    value: &'a str,
    target: &'a str,
    note: &'a str,
    /// How long it stays; for good without it.
    minutes: Option<u64>,
    group: &'a str,
}

fn add_rule(dir: &Path, rule: &NewRule, is_dry: bool) -> anyhow::Result<Value> {
    let NewRule { kind, value, target, note, minutes, group } = *rule;
    // The kernel's own check comes later, and names no target.
    let before = kernel::load_template(dir)?;
    let targets = core_lib::rules::targets(&before);
    if !targets.iter().any(|t| t == target) {
        bail!(tr!(
            "没有「{target}」，可以用的有：{}",
            "No “{target}”. You can use: {}",
            targets.join(&tr!("、", ", "))
        ));
    }
    let until = minutes.map(rules::end_after).transpose()?;
    let add = |t: &mut Value| match until {
        Some(end) => core_lib::rules::add_until(t, kind, value, target, note, end),
        None => core_lib::rules::add(t, kind, value, target, note, group),
    };
    let mut after = before.clone();
    add(&mut after)?;
    kernel::check_rules(dir, &after)?;
    let rule = |t: &Value| core_lib::rules::with_condition(t, kind, value);
    let (new, old) = (rule(&after)?, rule(&before)?);
    let groups = kernel::api().and_then(|a| a.groups()).unwrap_or_default();
    let plan = Plan {
        changed: before != after,
        what: tr!(
            "添加规则「{value}」走 {target}{}",
            "Add the rule “{value}” to {target}{}",
            minutes.map(|m| tr!("，{m} 分钟后到期", ", ends after {m} min")).unwrap_or_default()
        ),
        details: json!({
            "rule": new.map(|r| format!("{} {}", r.label, r.value)), "to": target, "until": until,
            "replaces": old.map(|r| r.target),
            "path": path(&groups, target),
            // Rules decide when a connection opens, but some take a new config.
            "closes_connections": if kernel::closes_connections(dir, &after)? { count(|_| true)? } else { 0 },
        }),
    };
    plan.carry_out(is_dry, || rules::change(dir, add))
}

/// A change with what it does, for others to look at before or after it is made.
struct Plan {
    /// Whether it makes a difference.
    changed: bool,
    what: String,
    details: Value,
}

impl Plan {
    /// Makes the change unless that is not wanted or nothing would differ, and notes it for the window.
    fn carry_out(self, is_dry: bool, change: impl FnOnce() -> anyhow::Result<()>) -> anyhow::Result<Value> {
        let mut reply = self.details;
        reply["changed"] = json!(self.changed);
        if is_dry {
            reply["dry_run"] = json!(true);
            reply["would"] = json!(self.what);
            return Ok(reply);
        }
        if self.changed {
            change()?;
            journal::info(&tr!("命令行或 AI 工具：{}", "Command line or AI tool: {}", self.what));
            lock(&DONE).push(self.what.clone());
        }
        reply["done"] = json!(self.what);
        Ok(reply)
    }
}

/// Something that comes with the app, by its path in it.
pub fn bundled(path: &str) -> anyhow::Result<PathBuf> {
    let app = std::env::current_exe()?;
    let there = app.parent().and_then(Path::parent).map(|contents| contents.join(path));
    there.filter(|t| t.exists()).context(tr!("这个版本没有附带这个文件", "This version does not come with this file"))
}

/// Shows the browser extension in the Finder, from where the user gives it to a browser.
pub fn show_extension() -> anyhow::Result<()> {
    let shown = Command::new("/usr/bin/open").arg("-R").arg(bundled("Resources/extension")?).status()?;
    if shown.success() { Ok(()) } else { bail!(tr!("无法打开访达", "Could not open Finder")) }
}

/// Puts the command where terminals look for commands, and gives its place there.
pub fn install() -> anyhow::Result<PathBuf> {
    let (tool, home) =
        (bundled("Helpers/yunfan")?, std::env::var_os("HOME").context(tr!("没有 HOME", "HOME is not set"))?);
    link(&tool, &PathBuf::from(home).join(".local/bin"))
}

fn link(tool: &Path, folder: &Path) -> anyhow::Result<PathBuf> {
    let place = folder.join("yunfan");
    std::fs::create_dir_all(folder)?;
    match std::fs::symlink_metadata(&place) {
        Ok(there) if there.is_symlink() => std::fs::remove_file(&place)?,
        Ok(_) => {
            bail!(tr!("{} 已经存在，不是云帆创建的", "{} already exists and was not made by Yunfan", place.display()))
        }
        Err(_) => {}
    }
    std::os::unix::fs::symlink(tool, &place)?;
    Ok(place)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_the_command_but_replaces_no_file() {
        let dir = tempfile::tempdir().unwrap();
        let (tool, folder) = (dir.path().join("tool"), dir.path().join("bin"));
        for _ in 0..2 {
            let place = link(&tool, &folder).unwrap();
            assert_eq!(std::fs::read_link(&place).unwrap(), tool);
        }
        std::fs::remove_file(folder.join("yunfan")).unwrap();
        std::fs::write(folder.join("yunfan"), "mine").unwrap();
        assert!(link(&tool, &folder).is_err());
    }
}
