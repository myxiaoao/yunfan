//! Backups.

use super::in_dir;
use crate::{backups, rules};
use nsh_core::prelude::*;
use std::path::Path;

/// A copy of the rules, the groups, the subscriptions and the settings.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct BackupEntry {
    /// Unix milliseconds, which also name it.
    pub time: f64,
    /// How many rules it has.
    pub rules: u32,
    /// How many subscriptions it has.
    pub subscriptions: u32,
}

/// Copies of the rules, the groups, the subscriptions and the settings. One is made before each change.
#[module]
pub struct Backups;

#[module]
impl Backups {
    /// Those kept, newest first.
    pub async fn list() -> Result<Vec<BackupEntry>, String> {
        let entries = in_dir(|dir| Ok(core_lib::backup::list(dir))).await?;
        let entry = |e: core_lib::backup::Entry| BackupEntry {
            time: e.time as f64,
            rules: e.rules as u32,
            subscriptions: e.subscriptions as u32,
        };
        Ok(entries.into_iter().map(entry).collect())
    }

    /// Goes back to one. What there is now is kept as a backup itself.
    pub async fn restore(time: f64) -> Result<(), String> {
        in_dir(move |dir| rules::restore(dir, &core_lib::backup::load(dir, time as u64)?)).await
    }

    /// Writes what there is now to a file, which needs the `password` to be read again unless that is empty.
    pub async fn export_to(path: String, password: String) -> Result<(), String> {
        in_dir(move |dir| backups::current(dir)?.export(Path::new(&path), &password)).await
    }

    /// Whether such a file needs a password.
    pub async fn is_locked(path: String) -> Result<bool, String> {
        in_dir(move |_| core_lib::backup::is_locked(Path::new(&path))).await
    }

    /// Restores from such a file. The `password` is empty for one without.
    pub async fn import_from(path: String, password: String) -> Result<(), String> {
        in_dir(move |dir| backups::take(dir, &core_lib::backup::Backup::import(Path::new(&path), &password)?)).await
    }
}
