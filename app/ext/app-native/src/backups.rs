//! Copies of the rules, the subscriptions and the settings, made before the user changes them.

use crate::kernel::{STORE_FILE, TEMPLATE_FILE, load_template};
use crate::{journal, rules, settings, subscriptions, updates};
use anyhow::bail;
use core_lib::backup::{self, Backup};
use core_lib::subscription::now;
use core_lib::tr;
use core_lib::webdav::Place;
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

/// Restores one that comes from outside, where somebody else may have made it.
pub fn take(dir: &Path, backup: &Backup) -> anyhow::Result<()> {
    if let Some(what) = backup.stranger() {
        bail!(tr!(
            "没有导入：文件里有云帆不会写入的内容（{what}），它可能让内核运行程序、读取本机文件，或向其他设备开放",
            "Not imported: the file has something Yunfan never writes ({what}). It could have the kernel run a program, read files of this Mac, or let other devices in"
        ));
    }
    rules::restore(dir, backup)
}

/// Puts one on the server of the user's. With `only_new`, not when it is the same as the last.
pub fn send(dir: &Path, only_new: bool) -> anyhow::Result<()> {
    let mut place = Place::load(dir)?;
    let result = current(dir).and_then(|backup| place.put(&backup, &updates::ways(), only_new));
    place.note(&result);
    // The user may have changed it meanwhile.
    let mut now = Place::load(dir)?;
    now.learn(place);
    now.save(dir)?;
    journal::failed(&tr!("备份到 WebDAV 失败", "Could not back up over WebDAV"), result)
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
