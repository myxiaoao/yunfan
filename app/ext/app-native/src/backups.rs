//! Copies of the rules, the subscriptions and the settings, made before the user changes them.

use crate::kernel::{STORE_FILE, TEMPLATE_FILE, load_template};
use crate::{journal, settings, subscriptions};
use core_lib::backup::{self, Backup};
use core_lib::subscription::now;
use core_lib::tr;
use std::path::{Path, PathBuf};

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

pub fn put_back(moved: &[(PathBuf, PathBuf)]) {
    moved.iter().for_each(|(from, to)| drop(std::fs::rename(to, from)));
}

/// Moves the files away that cannot be read, so a backup can come in their place, and gives where they were
/// and where they are. They stay: a person may still find something in them.
pub fn set_aside(dir: &Path) -> anyhow::Result<Vec<(PathBuf, PathBuf)>> {
    let is_broken = [
        (TEMPLATE_FILE, load_template(dir).is_err()),
        (STORE_FILE, subscriptions::load(dir).is_err()),
        (settings::FILE, settings::load(dir).is_err()),
    ];
    let mut moved = vec![];
    for (name, _) in is_broken.into_iter().filter(|(_, is_broken)| *is_broken) {
        let (from, to) = (dir.join(name), dir.join(format!("{name}.broken-{}", now())));
        std::fs::rename(&from, &to).inspect_err(|_| put_back(&moved))?;
        journal::warn(&tr!("{name} 已损坏，移到 {}", "{name} is damaged; moved to {}", to.display()));
        moved.push((from, to));
    }
    Ok(moved)
}
