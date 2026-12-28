//! How much went through the kernel, by day, node and program.

use crate::api::Snapshot;
use crate::subscription::{now, write_private};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::Path;

const FILE: &str = "traffic.json";
pub const KEPT_DAYS: usize = 90;
/// The nodes and programs a day that is over keeps, those that moved the most.
const KEPT_NAMES: usize = 50;

/// Bytes up and down.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Moved(pub u64, pub u64);

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Day {
    pub total: Moved,
    pub nodes: HashMap<String, Moved>,
    pub programs: HashMap<String, Moved>,
    /// Other devices of the network, by their address.
    pub devices: HashMap<String, Visit>,
}

/// What a device did on a day.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Visit {
    pub moved: Moved,
    /// Unix seconds.
    pub last: u64,
}

/// By `YYYY-MM-DD`.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Traffic(BTreeMap<String, Day>);

/// The sum of some days.
#[derive(Debug, Default, PartialEq)]
pub struct Summary {
    pub total: Moved,
    /// The one that moved the most first.
    pub nodes: Vec<(String, Moved)>,
    pub programs: Vec<(String, Moved)>,
    /// Oldest first, days without traffic left out.
    pub days: Vec<(String, Moved)>,
}

impl Moved {
    pub(crate) fn add(&mut self, other: Moved) {
        self.0 += other.0;
        self.1 += other.1;
    }

    pub(crate) fn sum(self) -> u64 {
        self.0 + self.1
    }
}

impl Traffic {
    pub fn load(dir: &Path) -> Self {
        let stored = fs::read(dir.join(FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok());
        stored.unwrap_or_default()
    }

    /// Without the days that are too long ago, also for one who uses the app now and then.
    pub fn kept(mut self, oldest: &str) -> Self {
        self.0.retain(|day, _| day.as_str() >= oldest);
        self
    }

    pub fn save(&self, dir: &Path) -> Result<()> {
        write_private(&dir.join(FILE), &serde_json::to_vec(self)?)
    }

    /// Adds what moved since the snapshot before.
    pub fn add(&mut self, today: &str, snapshot: &Snapshot) {
        if !self.0.contains_key(today) {
            self.start_day();
        }
        let day = self.0.entry(today.to_owned()).or_default();
        day.total.add(snapshot.moved);
        for (node, program, moved) in &snapshot.moved_by {
            day.nodes.entry(node.clone()).or_default().add(*moved);
            day.programs.entry(program.clone()).or_default().add(*moved);
        }
    }

    /// Adds what devices moved since the snapshot before.
    pub fn add_devices<'a>(&mut self, today: &str, moved: impl Iterator<Item = &'a (String, Moved)>) {
        for (address, moved) in moved {
            let day = self.0.entry(today.to_owned()).or_default();
            let visit = day.devices.entry(address.clone()).or_default();
            visit.moved.add(*moved);
            visit.last = now();
        }
    }

    /// The devices since the day `from`: what each moved today, and when it was there last.
    pub fn devices(&self, from: &str, today: &str) -> HashMap<String, Visit> {
        let mut all: HashMap<String, Visit> = HashMap::new();
        for (date, day) in self.0.range(from.to_owned()..) {
            for (address, visit) in &day.devices {
                let moved = if date == today { visit.moved } else { Moved::default() };
                all.insert(address.clone(), Visit { moved, last: visit.last });
            }
        }
        all
    }

    fn start_day(&mut self) {
        for day in self.0.values_mut() {
            for names in [&mut day.nodes, &mut day.programs] {
                *names = sorted(std::mem::take(names)).into_iter().take(KEPT_NAMES).collect();
            }
        }
        while self.0.len() >= KEPT_DAYS {
            self.0.pop_first();
        }
    }

    /// From the day `from` on.
    pub fn summary(&self, from: &str) -> Summary {
        let (mut total, mut nodes, mut programs, mut days) = (Moved::default(), HashMap::new(), HashMap::new(), vec![]);
        for (date, day) in self.0.range(from.to_owned()..) {
            total.add(day.total);
            for (sum, names) in [(&mut nodes, &day.nodes), (&mut programs, &day.programs)] {
                names.iter().for_each(|(name, moved)| sum.entry(name.clone()).or_insert(Moved::default()).add(*moved));
            }
            days.push((date.clone(), day.total));
        }
        Summary { total, nodes: sorted(nodes), programs: sorted(programs), days }
    }
}

fn sorted(names: HashMap<String, Moved>) -> Vec<(String, Moved)> {
    let mut names: Vec<_> = names.into_iter().collect();
    names.sort_by(|a, b| b.1.sum().cmp(&a.1.sum()).then_with(|| a.0.cmp(&b.0)));
    names
}

/// The local date some days ago, as `YYYY-MM-DD`.
pub fn date(days_ago: u32) -> String {
    // SAFETY: both functions only write to the values they are given.
    let day = unsafe {
        let mut now: libc::time_t = 0;
        libc::time(&mut now);
        let mut day: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut day);
        // Noon, so a day of 23 or 25 hours is no other day.
        (day.tm_hour, day.tm_mday, day.tm_isdst) = (12, day.tm_mday - days_ago as libc::c_int, -1);
        libc::mktime(&mut day);
        day
    };
    format!("{:04}-{:02}-{:02}", day.tm_year + 1900, day.tm_mon + 1, day.tm_mday)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(moved_by: &[(&str, &str, u64)]) -> Snapshot {
        let moved_by: Vec<_> = moved_by.iter().map(|(n, p, d)| (n.to_string(), p.to_string(), Moved(1, *d))).collect();
        Snapshot { moved: Moved(9, 100), moved_by, ..Snapshot::default() }
    }

    #[test]
    fn sums_days_by_node_and_program() {
        let dir = tempfile::tempdir().unwrap();
        let mut traffic = Traffic::load(dir.path());
        traffic.add("2026-01-01", &snapshot(&[("HK", "curl", 5)]));
        traffic.add("2026-01-02", &snapshot(&[("HK", "curl", 10), ("JP", "git", 50)]));
        traffic.add("2026-01-02", &snapshot(&[("HK", "git", 20)]));
        traffic.save(dir.path()).unwrap();
        let summary = Traffic::load(dir.path()).summary("2026-01-02");
        assert_eq!(summary.total, Moved(18, 200));
        assert_eq!(summary.nodes, [("JP".to_owned(), Moved(1, 50)), ("HK".to_owned(), Moved(2, 30))]);
        assert_eq!(summary.programs[0], ("git".to_owned(), Moved(2, 70)));
        assert_eq!(traffic.summary("2026-01-01").days.len(), 2);
    }

    #[test]
    fn forgets_old_days_and_small_names() {
        let mut traffic = Traffic::default();
        let names: Vec<String> = (0..60).map(|i| i.to_string()).collect();
        let many: Vec<_> = names.iter().map(|n| ("HK", n.as_str(), n.parse().unwrap())).collect();
        for day in 0..100 {
            traffic.add(&format!("2026-{:03}", day), &snapshot(&many));
        }
        assert_eq!(traffic.0.len(), KEPT_DAYS);
        assert_eq!(traffic.0["2026-050"].programs.len(), KEPT_NAMES);
        assert!(!traffic.0["2026-050"].programs.contains_key("0"));
        assert_eq!(traffic.kept("2026-090").0.len(), 10);
    }

    #[test]
    fn knows_the_days_before() {
        assert_eq!(date(0).len(), 10);
        assert!(date(31) < date(1) && date(1) < date(0));
    }
}
