//! Answers what other programs ask of the app, as far as the user allows.

use crate::kernel::{self, lock};
use crate::{journal, records, rules, services, settings};
use anyhow::{Context, bail};
use core_lib::agent::{self, SOCKET};
use core_lib::api::{Group, Monitor, path};
use core_lib::health::verdict;
use core_lib::traffic::{Moved, date};
use serde_json::{Value, json};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::Duration;

/// The group that takes what no rule sends elsewhere by name.
pub const MAIN: &str = "PROXY";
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
        "connections" => connections(&text("search"), number("limit", LIMIT) as usize),
        "traffic" => Ok(traffic(dir, number("days", 1) as u32)),
        "problems" => {
            let lines = core_lib::log::problems(dir, number("limit", LIMIT) as usize)?;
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
                minutes: arguments["minutes"].as_u64(),
            };
            add_rule(dir, &rule, is_dry)
        }
        _ => bail!("没有这个操作：{tool}"),
    }
}

/// The way most traffic takes, down to the node.
fn main_path(groups: &[Group], mode: &str) -> Vec<String> {
    let start = match mode {
        "direct" => "DIRECT",
        _ if groups.iter().any(|g| g.name == MAIN) => MAIN,
        _ => groups.first().map_or("DIRECT", |g| &g.name),
    };
    path(groups, start).into_iter().map(str::to_owned).collect()
}

fn status(dir: &Path) -> anyhow::Result<Value> {
    let settings = settings::load(dir)?;
    let port = kernel::port(dir).ok();
    // A port's password is none of theirs, only that it has one.
    let port_of = |p: core_lib::ports::Port| json!({ "port": p.port, "outbound": p.outbound, "rules": p.rules, "note": p.note, "needs_password": p.login.is_some(), "limit_mbps": p.limit });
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
    let rule = |r: core_lib::rules::Rule| json!({ "kind": r.label, "value": r.value, "target": r.target, "note": r.note, "paused": is_paused(&r.group), "group": r.group, "until": r.until });
    Ok(rules.into_iter().map(rule).filter(|r| has(r, search)).collect())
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
    let found = groups.iter().find(|g| g.name == group).with_context(|| format!("没有策略组「{group}」"))?;
    if !found.selectable {
        bail!("「{group}」是自动选择的，不能指定");
    }
    if !found.members.iter().any(|m| m == member) {
        bail!("「{group}」中没有「{member}」，可以用 nodes 查看完整名称");
    }
    let plan = Plan {
        changed: found.now != member,
        what: format!("{group} 切换到 {member}"),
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
        bail!("模式只能是 rule、global 或 direct");
    }
    let api = kernel::api()?;
    let (groups, from) = (kernel::groups()?, api.mode()?);
    let plan = Plan {
        changed: from != mode,
        what: format!("模式改为 {mode}"),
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
}

fn add_rule(dir: &Path, rule: &NewRule, is_dry: bool) -> anyhow::Result<Value> {
    let NewRule { kind, value, target, note, minutes } = *rule;
    // The kernel's own check comes later, and names no target.
    let before = kernel::load_template(dir)?;
    let targets = core_lib::rules::targets(&before);
    if !targets.iter().any(|t| t == target) {
        bail!("没有「{target}」，可以用的有：{}", targets.join("、"));
    }
    let until = minutes.map(rules::end_after).transpose()?;
    let add = |t: &mut Value| match until {
        Some(end) => core_lib::rules::add_until(t, kind, value, target, note, end),
        None => core_lib::rules::add(t, kind, value, target, note, ""),
    };
    let mut after = before.clone();
    add(&mut after)?;
    kernel::check_rules(dir, &after)?;
    let rule = |t: &Value| core_lib::rules::with_condition(t, kind, value);
    let (new, old) = (rule(&after)?, rule(&before)?);
    let groups = kernel::api().and_then(|a| a.groups()).unwrap_or_default();
    let plan = Plan {
        changed: before != after,
        what: format!(
            "添加规则「{value}」走 {target}{}",
            minutes.map(|m| format!("，{m} 分钟后到期")).unwrap_or_default()
        ),
        details: json!({
            "rule": new.map(|r| format!("{} {}", r.label, r.value)), "to": target, "until": until,
            "replaces": old.map(|r| r.target),
            "path": path(&groups, target),
            // Rules decide when a connection opens.
            "closes_connections": 0,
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
            journal::info(&format!("命令行或 AI 工具：{}", self.what));
            lock(&DONE).push(self.what.clone());
        }
        reply["done"] = json!(self.what);
        Ok(reply)
    }
}

/// Something that comes with the app, by its path in it.
fn bundled(path: &str) -> anyhow::Result<PathBuf> {
    let app = std::env::current_exe()?;
    let there = app.parent().and_then(Path::parent).map(|contents| contents.join(path));
    there.filter(|t| t.exists()).context("这个版本没有附带这个文件")
}

/// Shows the browser extension in the Finder, from where the user gives it to a browser.
pub fn show_extension() -> anyhow::Result<()> {
    let shown = Command::new("/usr/bin/open").arg("-R").arg(bundled("Resources/extension")?).status()?;
    if shown.success() { Ok(()) } else { bail!("无法打开访达") }
}

/// Puts the command where terminals look for commands, and gives its place there.
pub fn install() -> anyhow::Result<PathBuf> {
    let (tool, home) = (bundled("Helpers/yunfan")?, std::env::var_os("HOME").context("没有 HOME")?);
    link(&tool, &PathBuf::from(home).join(".local/bin"))
}

fn link(tool: &Path, folder: &Path) -> anyhow::Result<PathBuf> {
    let place = folder.join("yunfan");
    std::fs::create_dir_all(folder)?;
    match std::fs::symlink_metadata(&place) {
        Ok(there) if there.is_symlink() => std::fs::remove_file(&place)?,
        Ok(_) => bail!("{} 已经存在，不是云帆创建的", place.display()),
        Err(_) => {}
    }
    std::os::unix::fs::symlink(tool, &place)?;
    Ok(place)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_mode_to_the_node() {
        let group =
            |name: &str, now: &str| Group { name: name.into(), selectable: true, now: now.into(), members: vec![] };
        let groups = [group("A", "x"), group("PROXY", "NODE"), group("NODE", "n")];
        assert_eq!(main_path(&groups, "rule"), ["PROXY", "NODE", "n"]);
        assert_eq!(main_path(&groups, "direct"), ["DIRECT"]);
        assert_eq!(main_path(&groups[..1], "rule"), ["A", "x"]);
    }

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
