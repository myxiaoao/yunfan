//! The downloads of the rule sets, through the running kernel.

use crate::kernel::{self, binary, load_template, lock};
use crate::{journal, rules};
use anyhow::bail;
use core_lib::rule_sets::{self, RuleSet};
use core_lib::tr;
use serde_json::Value;
use std::path::Path;
use std::sync::Mutex;

static UPDATE: Mutex<()> = Mutex::new(());

pub fn list(dir: &Path) -> anyhow::Result<Vec<RuleSet>> {
    Ok(rule_sets::list(&load_template(dir)?, dir))
}

/// Downloads a new set and adds it. The kernel would not start with one it cannot get, so one that
/// cannot be downloaded is not added.
pub fn add(dir: &Path, name: &str, url: &str) -> anyhow::Result<()> {
    let mut template = load_template(dir)?;
    rule_sets::add(&mut template, name, url)?;
    download(dir, &template, &[name.trim().to_owned()])?;
    rules::change(dir, |t| rule_sets::add(t, name, url))
}

/// Has one come from another address, once what is there was downloaded and is good.
pub fn set_url(dir: &Path, name: &str, url: &str) -> anyhow::Result<()> {
    let mut template = load_template(dir)?;
    rule_sets::set_url(&mut template, name, url)?;
    download(dir, &template, &[name.to_owned()])?;
    rules::change(dir, |t| rule_sets::set_url(t, name, url))
}

/// Downloads these sets of `template`, and fails when one does not come.
pub fn download(dir: &Path, template: &Value, names: &[String]) -> anyhow::Result<()> {
    fetch(dir, template, names, &kernel::downloader()?)?;
    let wanted = rule_sets::list(template, dir).into_iter().filter(|s| names.contains(&s.name));
    match wanted.filter_map(|s| s.state.error).next() {
        Some(error) => bail!(error),
        None => Ok(()),
    }
}

/// Downloads these sets of `template`. Failures are kept in their state, which all of them share: one at a time.
pub fn fetch(dir: &Path, template: &Value, names: &[String], agent: &ureq::Agent) -> anyhow::Result<()> {
    let _update = lock(&UPDATE);
    rule_sets::update(template, dir, names, agent, &binary(dir)).map(drop)
}

/// Adds a rule for each of these sets, by name and address, and those sets that are not there yet. All in
/// one change: the kernel closes the connections as it learns of a set. `add` adds a rule for a set's name.
pub fn add_with_rules(
    dir: &Path,
    sets: &[(String, String)],
    add: impl Fn(&mut Value, &str) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    let before = list(dir)?;
    let mut template = load_template(dir)?;
    let ensure = |t: &mut Value| -> anyhow::Result<Vec<String>> {
        sets.iter().map(|(name, url)| rule_sets::ensure(t, name, url)).collect()
    };
    let new: Vec<String> = ensure(&mut template)?.into_iter().filter(|n| before.iter().all(|s| s.name != *n)).collect();
    if !new.is_empty() {
        download(dir, &template, &new)?;
    }
    rules::change(dir, |t| {
        // Each goes before the one added last.
        ensure(t)?.iter().rev().try_for_each(|name| add(t, name))
    })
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
    let _ = journal::failed(
        &tr!("没有清理不用的规则集文件", "Could not remove files of rule sets that are gone"),
        rule_sets::tidy(&load_template(dir)?, dir),
    );
    let failed = list(dir)?.into_iter().filter(|s| names.contains(&s.name));
    let failed: Vec<_> = failed.filter_map(|s| Some((s.name, s.state.error?))).collect();
    journal::info(&tr!("更新了 {} 个规则集", "Updated rule sets: {}", names.len() - failed.len()));
    failed.iter().for_each(|(name, error)| {
        journal::warn(&tr!("规则集「{name}」更新失败：{error}", "Could not update the rule set “{name}”: {error}"))
    });
    Ok(true)
}

/// Downloads the sets whose time has come. Without a node most cannot be reached, and a failure would
/// put off the first download by half an hour, so new ones wait for the first node.
pub fn update_due(dir: &Path, minutes: Option<u64>) -> anyhow::Result<bool> {
    let has_nodes = kernel::has_nodes();
    update(dir, |s| s.is_due(minutes) && (has_nodes || s.state.updated.is_some()))
}
