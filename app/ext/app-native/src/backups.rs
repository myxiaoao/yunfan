//! Copies of the rules, the subscriptions and the settings, made before the user changes them.

use crate::kernel::load_template;
use crate::{settings, subscriptions};
use core_lib::backup::{self, Backup};
use std::path::Path;

pub fn current(dir: &Path) -> anyhow::Result<Backup> {
    Ok(Backup {
        template: load_template(dir)?,
        subscriptions: subscriptions::load(dir)?,
        settings: Some(settings::preferences(dir)?),
    })
}

/// To be called before a change.
pub fn keep(dir: &Path) -> anyhow::Result<()> {
    backup::save(dir, &current(dir)?)
}
