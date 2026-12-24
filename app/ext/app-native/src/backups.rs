//! Copies of the rules and the subscriptions, made before the user changes them.

use crate::kernel::load_template;
use crate::subscriptions;
use core_lib::backup::{self, Backup};
use std::path::Path;

pub fn current(dir: &Path) -> anyhow::Result<Backup> {
    Ok(Backup { template: load_template(dir)?, subscriptions: subscriptions::load(dir)? })
}

/// To be called before a change.
pub fn keep(dir: &Path) -> anyhow::Result<()> {
    backup::save(dir, &current(dir)?)
}
