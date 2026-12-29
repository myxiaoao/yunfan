//! Brings in the config of another program, from a file or an address, or the rules that come with the app.

use crate::{backups, journal, kernel, rules, subscriptions, updates};
use anyhow::{Context, bail};
use core_lib::backup::Backup;
use core_lib::import::{self, Report, Skipped, Wish, rest_stays};
use core_lib::rule_sets;
use core_lib::subscription::{self, Store, Subscription};
use core_lib::tr;
use serde_json::json;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

/// A config is text, and one of this size is none.
const MAX_SIZE: u64 = 16 << 20;

/// What was looked at last, so what is brought in is what was shown.
static SEEN: Mutex<Option<Seen>> = Mutex::new(None);

#[derive(Clone)]
enum Seen {
    /// The text of a config, and where it came from.
    Config {
        from: String,
        text: String,
    },
    Shipped,
}

/// What `from`, a path or an address, would add. Nothing changes yet.
pub fn look(dir: &Path, from: &str) -> anyhow::Result<Report> {
    let from = from.trim();
    let text = if is_address(from) { subscription::download(from, &updates::ways())? } else { read(Path::new(from))? };
    let (_, mut report) = merged(backups::current(dir)?, from, &text, false)?;
    // What the user decides beside the list is not in it.
    if report.rest.is_some() {
        report.skipped.retain(|s| s.why != rest_stays());
    }
    *kernel::lock(&SEEN) = Some(Seen::Config { from: from.to_owned(), text });
    Ok(report)
}

/// The same for the rules that come with the app, for somebody whose own are older or changed.
pub fn look_at_shipped(dir: &Path) -> anyhow::Result<Report> {
    let (_, report) = with_shipped(backups::current(dir)?)?;
    *kernel::lock(&SEEN) = Some(Seen::Shipped);
    Ok(report)
}

/// The sets come later by themselves, as for a new user.
fn with_shipped(now: Backup) -> anyhow::Result<(Backup, Report)> {
    let mut all = Backup { settings: None, ..now };
    let report = import::bring_back(&kernel::shipped()?, &mut all.template)?;
    Ok((all, report))
}

/// The same for what a subscription has besides its nodes. Its address stays here.
pub fn look_into(dir: &Path, id: &str) -> anyhow::Result<Report> {
    let found = subscriptions::load(dir)?.into_iter().find(|s| s.id == id);
    look(dir, &found.context(tr!("没有这个订阅", "No such subscription"))?.url)
}

fn is_address(from: &str) -> bool {
    from.starts_with("https://") || from.starts_with("http://")
}

/// Adds what was looked at last. With `takes_rest`, what no rule takes goes where that sends it.
pub fn bring_in(dir: &Path, takes_rest: bool) -> anyhow::Result<Report> {
    let seen = kernel::lock(&SEEN).clone().context(tr!("请先选择要导入的配置", "Choose a config to import first"))?;
    let result = match seen {
        Seen::Config { from, text } => add(dir, &from, &text, takes_rest),
        Seen::Shipped => rules::replace(dir, with_shipped),
    };
    let report = journal::failed(&tr!("导入失败", "Import failed"), result)?;
    journal::info(&tr!(
        "导入了「{}」：{} 个节点，{} 条规则",
        "Imported “{}”: nodes {}, rules {}",
        report.name,
        report.nodes,
        report.rules
    ));
    *kernel::lock(&SEEN) = None;
    Ok(report)
}

fn read(path: &Path) -> anyhow::Result<String> {
    if std::fs::metadata(path).context(tr!("无法读取文件", "Could not read the file"))?.len() > MAX_SIZE {
        bail!(tr!("文件太大，不像是配置", "The file is too large for a config"));
    }
    std::fs::read_to_string(path).context(tr!("无法读取文件", "Could not read the file"))
}

/// What there is with the config in it.
fn merged(now: Backup, from: &str, text: &str, takes_rest: bool) -> anyhow::Result<(Backup, Report)> {
    let mut all = Backup { settings: None, ..now };
    let mut store = Store { subscriptions: all.subscriptions };
    let draft = import::read(text)?;
    // The next version of a file may lie elsewhere, and is known by what it calls itself.
    let own_name = draft.name.clone().filter(|name| !name.is_empty() && !is_address(from));
    // Another way for the rest than the one that came with the app is the user's own choice.
    let is_untouched = kernel::has_shipped_main_way(&all.template);
    let wish = Wish {
        from: own_name.as_deref().unwrap_or(from),
        follows: is_address(from) && subscription::can_follow(text),
        takes_rest: takes_rest && is_untouched,
    };
    let mut report = import::merge(draft, &name_of(from), &wish, &mut all.template, &mut store)?;
    report.rest = report.rest.filter(|_| is_untouched);
    all.subscriptions = store.subscriptions;
    Ok((all, report))
}

/// The name of the file, or the host of an address: the rest of it can be a password.
fn name_of(from: &str) -> String {
    let host = from.split_once("://").and_then(|(_, rest)| rest.split(['/', '?', ':']).next());
    let file = || Path::new(from).file_stem().map(|n| n.to_string_lossy().into_owned());
    host.map(str::to_owned).or_else(file).unwrap_or_else(|| tr!("导入", "Import"))
}

/// Downloads what it takes first, and then puts it into what there is by then: the user may change something
/// meanwhile.
fn add(dir: &Path, from: &str, text: &str, takes_rest: bool) -> anyhow::Result<Report> {
    let (draft, planned) = merged(backups::current(dir)?, from, text, takes_rest)?;
    let has_nodes = subscriptions::load(dir)?.iter().any(Subscription::gives_nodes);
    // The nodes there are stay when the kernel takes none of those that come in their place.
    for old in subscriptions::load(dir)?.iter().filter(|s| s.gives_nodes()) {
        let new = draft.subscriptions.iter().find(|s| s.id == old.id);
        if let Some(new) = new.filter(|s| json!(s.nodes) != json!(old.nodes)) {
            subscriptions::check(dir, &new.nodes)?;
        }
    }
    // Most sets cannot be reached without a node, and the first ones come with this.
    if !planned.sets.is_empty() && has_nodes {
        let agent = kernel::downloader().context(tr!(
            "配置中有规则集，要先启动内核才能下载",
            "The config has rule sets. Start the kernel to download them"
        ))?;
        rule_sets::update(&draft.template, dir, &planned.sets, &agent, &kernel::binary(dir))?;
    }
    let is_new = |s: &&Subscription| planned.subscriptions.contains(&s.name);
    let fetch = |s: &Subscription| (s.url.clone(), subscription::fetch(&s.url, &updates::ways()));
    let mut fetched: HashMap<String, _> = draft.subscriptions.iter().filter(is_new).map(fetch).collect();
    rules::replace(dir, |now| {
        let (mut all, mut report) = merged(now, from, text, takes_rest)?;
        if !report.sets.is_empty() && !has_nodes {
            rule_sets::put_off(&mut all.template, &report.sets);
            let what = tr!("{} 个规则集", "Rule sets ({})", report.sets.len());
            report.skipped.push(Skipped {
                what,
                why: tr!(
                    "有节点后会自动下载，在那之前相关规则不起作用",
                    "downloaded once there are nodes; until then their rules have no effect"
                ),
            });
        } else {
            let sets = rule_sets::list(&all.template, dir).into_iter().filter(|s| report.sets.contains(&s.name));
            let failed: Vec<(String, String)> = sets.filter_map(|s| Some((s.name, s.state.error?))).collect();
            for (name, error) in failed {
                let count = import::drop_sets(&mut all.template, std::slice::from_ref(&name))?;
                report.rules -= count.min(report.rules);
                report.sets.retain(|s| *s != name);
                report.skipped.push(Skipped {
                    what: tr!("规则集 {name} 和它的 {count} 条规则", "Rule set {name} and its rules ({count})"),
                    why: error,
                });
            }
        }
        for new in all.subscriptions.iter_mut().filter(|s| report.subscriptions.contains(&s.name)) {
            let Some(result) = fetched.remove(&new.url) else { continue };
            new.apply(result);
            if let Some(error) = &new.error {
                let what = tr!("订阅 {} 的节点", "Nodes of the subscription {}", new.name);
                report
                    .skipped
                    .push(Skipped {
                        what, why: tr!("{error}，稍后会重试", "{error}; will be tried again later")
                    });
            }
        }
        Ok((all, report))
    })
}
