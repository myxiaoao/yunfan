//! The downloads of the rule sets, through the running kernel.

use crate::kernel::{self, binary, load_template, lock};
use core_lib::rule_sets::{self, RuleSet};
use std::path::Path;
use std::sync::Mutex;

static UPDATE: Mutex<()> = Mutex::new(());

pub fn list(dir: &Path) -> anyhow::Result<Vec<RuleSet>> {
    Ok(rule_sets::list(&load_template(dir)?, dir))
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
    Ok(true)
}
