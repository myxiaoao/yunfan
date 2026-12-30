//! What tells others about a problem: versions, the state, and what went wrong lately. Nothing in it says
//! who the user is, what they pay for, or where they go.

use crate::{kernel, rule_sets, settings, subscriptions};
use core_lib::api::node_behind;
use core_lib::log::{self, Search, scrub};
use core_lib::traffic::date;
use core_lib::{journal, networks, ports, rules, tr};
use std::path::Path;
use std::process::Command;

/// The lines of the app's own log, and the kinds of problems.
const NOTED: usize = 30;
const KINDS: usize = 12;

pub fn write(dir: &Path) -> anyhow::Result<String> {
    let template = kernel::load_template(dir)?;
    let (settings, subscriptions) = (settings::load(dir)?, subscriptions::load(dir)?);
    let mut names: Vec<String> = subscriptions.iter().map(|s| s.name.clone()).collect();
    names.extend(subscriptions.iter().flat_map(|s| s.nodes.iter().map(|n| n.name.clone())));
    names.extend(networks::list(&template).into_iter().map(|n| n.name));
    // As a file has it, `DIRECT / HK` is one name and not two with a slash between.
    names.extend(subscriptions.iter().flat_map(core_lib::config::tags).flatten());

    let mut text = vec![versions(dir)];
    let is_on = |on: bool| if on { tr!("开", "on") } else { tr!("关", "off") };
    let api = kernel::api().ok();
    let groups = api.as_ref().and_then(|a| a.groups().ok()).unwrap_or_default();
    let mode = api.as_ref().and_then(|a| a.mode().ok()).unwrap_or_default();
    text.push(tr!(
        "内核：{}，root 权限{}，TUN {}，系统代理{}，共享 {}，Tailscale {}",
        "Kernel: {}, root permission {}, TUN {}, system proxy {}, sharing {}, Tailscale {}",
        if api.is_some() { tr!("运行中", "running") } else { tr!("没有运行", "not running") },
        is_on(settings::is_authorized(dir)),
        is_on(settings.tun),
        is_on(settings.system_proxy),
        serde_json::to_value(settings.share)?.as_str().unwrap_or_default(),
        is_on(settings.tailscale)
    ));
    let usable = |s: &core_lib::subscription::Subscription| s.nodes.iter().filter(|n| n.outbound.is_ok()).count();
    text.push(tr!(
        "订阅：{}（启用 {}，更新失败 {}），节点 {}（可用 {}）",
        "Subscriptions: {} (enabled {}, failed {}), nodes {} (usable {})",
        subscriptions.len(),
        subscriptions.iter().filter(|s| s.enabled).count(),
        subscriptions.iter().filter(|s| s.error.is_some()).count(),
        subscriptions.iter().map(|s| s.nodes.len()).sum::<usize>(),
        subscriptions.iter().map(usable).sum::<usize>()
    ));
    if !groups.is_empty() {
        let node = node_behind(&groups, &kernel::main_way(&mode)).to_owned();
        let kind = subscriptions.iter().find_map(|s| {
            let at = core_lib::config::tags(s).iter().position(|t| t.as_ref() == Some(&node))?;
            Some(s.nodes[at].protocol.clone())
        });
        let delay = kernel::delay_of(&groups, &node).map_or("–".into(), |ms| format!("{ms} ms"));
        text.push(tr!(
            "模式：{mode}，正在用：{}，延迟 {delay}",
            "Mode: {mode}, in use: {}, delay {delay}",
            // The direct way and groups without nodes have names of the app's.
            kind.unwrap_or(node)
        ));
    }
    let sets = rule_sets::list(dir)?;
    text.push(tr!(
        "规则：{}，规则集 {}（更新失败 {}），端口 {}，按网络切换 {}",
        "Rules: {}, rule sets {} (failed {}), ports {}, networks {}",
        rules::list(&template).len(),
        sets.len(),
        sets.iter().filter(|s| s.state.failures > 0).count(),
        ports::list(&template).len(),
        networks::list(&template).len()
    ));

    text.push(tr!("\n昨天和今天的警告和错误：", "\nProblems of yesterday and today:"));
    text.extend(problems(dir, &names)?);
    text.push(tr!("\n云帆的日志：", "\nThe log of Yunfan:"));
    let noted = journal::search(dir, &Search::new(""), NOTED)?;
    text.extend(noted.iter().map(|l| format!("{} {} {} {}", l.date, l.time, l.level, scrub(&l.message, &names))));
    Ok(text.join("\n") + "\n")
}

fn versions(dir: &Path) -> String {
    let system = Command::new("/usr/bin/sw_vers").arg("-productVersion").output();
    let system = system.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned()).unwrap_or_default();
    let kernel = core_lib::update::installed(&kernel::binary(dir)).unwrap_or_default();
    let app = env!("CARGO_PKG_VERSION");
    tr!("云帆 {app}，sing-box {kernel}，macOS {system}", "Yunfan {app}, sing-box {kernel}, macOS {system}")
}

/// Each kind once, with how often there was one, the most frequent first.
fn problems(dir: &Path, names: &[String]) -> anyhow::Result<Vec<String>> {
    let since = date(1);
    let mut kinds: Vec<(String, usize, String)> = vec![];
    for line in log::problems(dir, &Search::new(""), 1000)?.into_iter().filter(|l| l.date >= since) {
        let (what, at) = (scrub(&line.message, names), format!("{} {}", line.date, line.time));
        match kinds.iter_mut().find(|(known, ..)| *known == what) {
            Some((_, count, last)) => (*count, *last) = (*count + 1, at),
            None => kinds.push((what, 1, at)),
        }
    }
    kinds.sort_by_key(|(_, count, _)| std::cmp::Reverse(*count));
    if kinds.is_empty() {
        return Ok(vec![tr!("没有", "none")]);
    }
    let shown = kinds.into_iter().take(KINDS);
    Ok(shown.map(|(what, count, at)| tr!("{count} 次，最后 {at}：{what}", "{count}×, last {at}: {what}")).collect())
}
