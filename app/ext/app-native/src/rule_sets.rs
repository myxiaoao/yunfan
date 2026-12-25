//! The downloads of the rule sets, through the running kernel.

use crate::kernel::{self, binary, load_template, lock};
use crate::{journal, rules};
use anyhow::bail;
use core_lib::rule_sets::{self, RuleSet};
use std::path::Path;
use std::sync::Mutex;

static UPDATE: Mutex<()> = Mutex::new(());

pub fn list(dir: &Path) -> anyhow::Result<Vec<RuleSet>> {
    Ok(rule_sets::list(&load_template(dir)?, dir))
}

/// Downloads a new set and adds it. The kernel would not start with one it cannot get, so one that
/// cannot be downloaded is not added.
pub fn add(dir: &Path, name: &str, url: &str) -> anyhow::Result<()> {
    let update = lock(&UPDATE);
    let mut template = load_template(dir)?;
    rule_sets::add(&mut template, name, url)?;
    let name = name.trim();
    rule_sets::update(&template, dir, &[name.to_owned()], &kernel::downloader()?, &binary(dir))?;
    let added = rule_sets::list(&template, dir).into_iter().find(|s| s.name == name);
    if let Some(error) = added.and_then(|s| s.state.error) {
        bail!(error);
    }
    drop(update);
    rules::change(dir, |t| rule_sets::add(t, name, url))
}

/// Downloads the sets `wanted` picks; whether there were any. Failures are kept in their state.
pub fn update(dir: &Path, wanted: impl Fn(&RuleSet) -> bool) -> anyhow::Result<bool> {
    let _update = lock(&UPDATE);
    let names: Vec<String> = list(dir)?.into_iter().filter(wanted).map(|s| s.name).collect();
    if names.is_empty() {
        return Ok(false);
    }
    // The kernel sees changed files by itself. It has to be told of new ones.
    if rule_sets::update(&load_template(dir)?, dir, &names, &kernel::downloader()?, &binary(dir))? {
        kernel::apply(dir)?;
    }
    let failed = list(dir)?.into_iter().filter(|s| names.contains(&s.name));
    let failed: Vec<_> = failed.filter_map(|s| Some((s.name, s.state.error?))).collect();
    journal::info(&format!("更新了 {} 个规则集", names.len() - failed.len()));
    failed.iter().for_each(|(name, error)| journal::warn(&format!("规则集「{name}」更新失败：{error}")));
    Ok(true)
}

/// Downloads the sets whose time has come. Without a node most cannot be reached, and a failure would
/// put off the first download by half an hour, so new ones wait for the first node.
pub fn update_due(dir: &Path, minutes: Option<u64>) -> anyhow::Result<bool> {
    let has_nodes = kernel::has_nodes();
    update(dir, |s| s.is_due(minutes) && (has_nodes || s.state.updated.is_some()))
}
