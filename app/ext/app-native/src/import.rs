//! Brings in the config of another program, from a file or an address.

use crate::{backups, journal, kernel, rules};
use anyhow::{Context, bail};
use core_lib::backup::Backup;
use core_lib::import::{self, Report, Skipped};
use core_lib::rule_sets;
use core_lib::subscription::{self, Store};
use std::path::Path;
use std::sync::Mutex;

/// A config is text, and one of this size is none.
const MAX_SIZE: u64 = 16 << 20;

/// The text that was looked at last and where it came from, so what is brought in is what was shown.
static SEEN: Mutex<Option<(String, String)>> = Mutex::new(None);

/// What `from`, a path or an address, would add. Nothing changes yet.
pub fn look(dir: &Path, from: &str) -> anyhow::Result<Report> {
    let from = from.trim();
    let is_address = from.starts_with("https://") || from.starts_with("http://");
    let text = if is_address { subscription::download(from)? } else { read(Path::new(from))? };
    let (_, report) = merged(dir, from, &text)?;
    *kernel::lock(&SEEN) = Some((from.to_owned(), text));
    Ok(report)
}

/// Adds what was looked at last.
pub fn bring_in(dir: &Path) -> anyhow::Result<Report> {
    let (from, text) = kernel::lock(&SEEN).clone().context("请先选择要导入的配置")?;
    let result = add(dir, &from, &text);
    let report = journal::failed("导入失败", result)?;
    journal::info(&format!("导入了「{}」：{} 个节点，{} 条规则", report.name, report.nodes, report.rules));
    *kernel::lock(&SEEN) = None;
    Ok(report)
}

fn read(path: &Path) -> anyhow::Result<String> {
    if std::fs::metadata(path).context("无法读取文件")?.len() > MAX_SIZE {
        bail!("文件太大，不像是配置");
    }
    std::fs::read_to_string(path).context("无法读取文件")
}

fn merged(dir: &Path, from: &str, text: &str) -> anyhow::Result<(Backup, Report)> {
    let mut all = Backup { settings: None, ..backups::current(dir)? };
    let mut store = Store { subscriptions: all.subscriptions };
    let report = import::merge(import::read(text)?, &name_of(from), &mut all.template, &mut store)?;
    all.subscriptions = store.subscriptions;
    Ok((all, report))
}

/// The name of the file, or the host of an address: the rest of it can be a password.
fn name_of(from: &str) -> String {
    let host = from.split_once("://").and_then(|(_, rest)| rest.split(['/', '?', ':']).next());
    let file = || Path::new(from).file_stem().map(|n| n.to_string_lossy().into_owned());
    host.map(str::to_owned).or_else(file).unwrap_or_else(|| "导入".into())
}

fn add(dir: &Path, from: &str, text: &str) -> anyhow::Result<Report> {
    let (mut all, mut report) = merged(dir, from, text)?;
    if !report.sets.is_empty() {
        let agent = kernel::downloader().context("配置中有规则集，要通过内核下载")?;
        rule_sets::update(&all.template, dir, &report.sets, &agent, &kernel::binary(dir))?;
        let sets = rule_sets::list(&all.template, dir).into_iter().filter(|s| report.sets.contains(&s.name));
        let failed: Vec<(String, String)> = sets.filter_map(|s| Some((s.name, s.state.error?))).collect();
        for (name, error) in failed {
            let count = import::drop_sets(&mut all.template, std::slice::from_ref(&name))?;
            report.rules -= count.min(report.rules);
            report.sets.retain(|s| *s != name);
            report.skipped.push(Skipped { what: format!("规则集 {name} 和它的 {count} 条规则"), why: error });
        }
    }
    for new in all.subscriptions.iter_mut().filter(|s| report.subscriptions.contains(&s.name)) {
        let url = new.url.clone();
        new.apply(subscription::fetch(&url));
        if let Some(error) = &new.error {
            report
                .skipped
                .push(Skipped {
                    what: format!("订阅 {} 的节点", new.name), why: format!("{error}，稍后会重试")
                });
        }
    }
    rules::replace(dir, &all)?;
    Ok(report)
}
