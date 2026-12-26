//! Copies of what the user cannot download again: the rules with their groups, the subscriptions,
//! and the settings.

use crate::rules;
use crate::subscription::{Subscription, write_private};
use crate::tr;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const FOLDER: &str = "backups";
/// The latest backups that are kept.
const KEPT: usize = 10;
/// The days that keep one more each, so a busy hour does not push out last week.
const KEPT_DAYS: usize = 7;
const DAY_MS: u64 = 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Backup {
    pub template: Value,
    pub subscriptions: Vec<Subscription>,
    /// The app's settings as it stores them. Older backups have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings: Option<Value>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// Unix milliseconds, which also name it.
    pub time: u64,
    pub rules: usize,
    pub subscriptions: usize,
}

impl Backup {
    /// Whether the user would call them the same: nodes and times change with every download.
    fn is_same(&self, other: &Backup) -> bool {
        let chosen = |b: &Backup| -> Vec<_> {
            // Nodes put in by hand are the user's too.
            let own = |s: &Subscription| s.is_manual().then(|| json!(s.nodes));
            b.subscriptions.iter().map(|s| (s.name.clone(), s.url.clone(), s.enabled, s.interval, own(s))).collect()
        };
        self.template == other.template && self.settings == other.settings && chosen(self) == chosen(other)
    }

    /// Readable by the user only: the subscriptions' addresses are secrets.
    pub fn write(&self, path: &Path) -> Result<()> {
        write_private(path, &serde_json::to_vec_pretty(self)?)
    }

    pub fn read(path: &Path) -> Result<Self> {
        let bytes = fs::read(path).context(tr!("无法读取备份", "Could not read the backup"))?;
        let backup: Self =
            serde_json::from_slice(&bytes).ok().context(tr!("这不是云帆的备份文件", "This is not a Yunfan backup"))?;
        if !backup.template["outbounds"].is_array() {
            bail!(tr!("备份中没有策略组", "The backup has no policy groups"));
        }
        Ok(backup)
    }
}

/// Keeps `backup`, unless the latest one is the same.
pub fn save(dir: &Path, backup: &Backup) -> Result<()> {
    let folder = dir.join(FOLDER);
    fs::create_dir_all(&folder)?;
    let latest = times(dir).first().and_then(|t| load(dir, *t).ok());
    if latest.is_some_and(|l| l.is_same(backup)) {
        return Ok(());
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
    backup.write(&path(dir, now))?;
    for old in outdated(&times(dir)) {
        fs::remove_file(path(dir, old))?;
    }
    Ok(())
}

/// Newest first. A file that cannot be read is left out.
pub fn list(dir: &Path) -> Vec<Entry> {
    let entry = |time| {
        let backup = load(dir, time).ok()?;
        Some(Entry { time, rules: rules::list(&backup.template).len(), subscriptions: backup.subscriptions.len() })
    };
    times(dir).into_iter().filter_map(entry).collect()
}

pub fn load(dir: &Path, time: u64) -> Result<Backup> {
    Backup::read(&path(dir, time))
}

fn path(dir: &Path, time: u64) -> PathBuf {
    dir.join(FOLDER).join(format!("{time}.json"))
}

/// Newest first.
fn times(dir: &Path) -> Vec<u64> {
    let files = fs::read_dir(dir.join(FOLDER)).into_iter().flatten().flatten();
    let mut times: Vec<u64> =
        files.filter_map(|f| f.file_name().to_str()?.strip_suffix(".json")?.parse().ok()).collect();
    times.sort_by(|a, b| b.cmp(a));
    times
}

fn outdated(times: &[u64]) -> Vec<u64> {
    let mut days = HashSet::new();
    let mut old = vec![];
    for (i, time) in times.iter().enumerate() {
        let is_first_of_day = days.insert(time / DAY_MS);
        if i >= KEPT && !(is_first_of_day && days.len() <= KEPT_DAYS) {
            old.push(*time);
        }
    }
    old
}

#[cfg(test)]
mod tests {
    use super::*;

    fn backup(target: &str) -> Backup {
        Backup {
            template: json!({ "outbounds": [], "route": { "final": target } }),
            subscriptions: vec![],
            settings: None,
        }
    }

    #[test]
    fn keeps_each_change_once() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(list(dir.path()), []);
        save(dir.path(), &backup("A")).unwrap();
        save(dir.path(), &backup("A")).unwrap();
        let entries = list(dir.path());
        assert_eq!((entries.len(), entries[0].rules), (1, 1));
        std::thread::sleep(std::time::Duration::from_millis(2));
        save(dir.path(), &backup("B")).unwrap();
        let entries = list(dir.path());
        assert_eq!(entries.len(), 2);
        assert_eq!(load(dir.path(), entries[0].time).unwrap().template["route"]["final"], "B");
    }

    #[test]
    fn refuses_other_files() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.json");
        for text in ["", "{}", r#"{"template":{},"subscriptions":[]}"#] {
            fs::write(&file, text).unwrap();
            assert!(Backup::read(&file).is_err(), "{text}");
        }
    }

    #[test]
    fn keeps_the_latest_and_one_a_day() {
        // Twelve today, then two on each of the nine days before.
        let today = (0..12).map(|i| 100 * DAY_MS + 50 - i);
        let before = (1..10).flat_map(|d| [(100 - d) * DAY_MS + 9, (100 - d) * DAY_MS + 3]);
        let times: Vec<u64> = today.chain(before).collect();
        let old = outdated(&times);
        let kept: Vec<u64> = times.iter().copied().filter(|t| !old.contains(t)).collect();
        assert_eq!(kept.len(), 10 + 6);
        assert_eq!(kept[10], 99 * DAY_MS + 9);
        assert_eq!(kept[15], 94 * DAY_MS + 9);
    }
}
