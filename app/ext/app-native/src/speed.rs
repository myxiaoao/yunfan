//! Keeps the groups that go by download speed on their fastest node.

use crate::journal;
use crate::kernel::{self, lock};
use core_lib::api::{Api, Group};
use core_lib::speed;
use core_lib::tr;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const EVERY: Duration = Duration::from_secs(60 * 60);
/// How often to see whether the node in use still answers, which other tests find out.
const LOOK: Duration = Duration::from_secs(5);
/// A failure is not met with one download after another.
const PAUSE: Duration = Duration::from_secs(60);

/// Bytes a second of each node in its last download.
static SPEEDS: Mutex<Option<HashMap<String, u64>>> = Mutex::new(None);
/// Set when the user asks for a test.
static ASKED: AtomicBool = AtomicBool::new(false);

pub fn of(node: &str) -> Option<u64> {
    lock(&SPEEDS).as_ref()?.get(node).copied()
}

pub fn ask() {
    ASKED.store(true, Ordering::Relaxed);
}

/// Chooses every hour, when the members change, and when the node in use fails, as long as the kernel
/// with this id runs.
pub fn keep(dir: &Path, api: &Api, id: u64) {
    let mut last: Option<(Instant, Vec<Vec<String>>)> = None;
    while kernel::runs(id) {
        // Most have no such group, and nothing to ask the kernel for.
        let all = if kernel::has_by_speed() { kernel::groups().unwrap_or_default() } else { vec![] };
        let groups: Vec<Group> = all.into_iter().filter(|g| kernel::is_by_speed(&g.name)).collect();
        let members: Vec<_> = groups.iter().map(|g| g.members.clone()).collect();
        let age = last.as_ref().map(|(at, _)| at.elapsed());
        let is_new = last.as_ref().is_none_or(|(_, before)| *before != members);
        let fails = || groups.iter().any(|g| kernel::delay_of(&groups, &g.now) == Some(0));
        let is_due =
            is_new || ASKED.swap(false, Ordering::Relaxed) || age > Some(EVERY) || (age > Some(PAUSE) && fails());
        if is_due && !groups.is_empty() {
            let _ = choose(dir, api, &groups);
        }
        if is_due {
            last = Some((Instant::now(), members));
        }
        std::thread::sleep(LOOK);
    }
}

fn choose(dir: &Path, api: &Api, groups: &[Group]) -> anyhow::Result<()> {
    let (entry, nodes) = kernel::test_entry()?;
    // A node in several groups downloads once.
    let mut measured: HashMap<String, Option<u64>> = HashMap::new();
    for group in groups {
        kernel::test_delays(dir, Some(&group.name))?;
        // What was measured by place says nothing under another config. The next look sees the members.
        if !kernel::is_current(&nodes) {
            return Ok(());
        }
        let delay = |m: &&String| kernel::delay_of(&[], m).filter(|d| *d > 0);
        let mut answering: Vec<&String> =
            group.members.iter().filter(|m| nodes.contains(m) && delay(m).is_some()).collect();
        answering.sort_by_key(|m| delay(m));
        // Without any the network is down, and no node is better.
        let Some(first) = answering.first() else { continue };
        let is_alive = answering.contains(&&group.now);
        if !is_alive {
            // The downloads take their time.
            api.select(&group.name, first)?;
        }
        let now = if is_alive { group.now.clone() } else { first.to_string() };
        let tried = answering.iter().enumerate().filter(|(i, m)| *i < speed::TRIED || ***m == now).map(|(_, m)| *m);
        let mut speeds = vec![];
        for node in tried {
            let index = nodes.iter().position(|n| n == node);
            let speed = *measured.entry(node.clone()).or_insert_with(|| index.and_then(|i| speed::measure(&entry, i)));
            if !kernel::is_current(&nodes) {
                return Ok(());
            }
            speeds.extend(speed.map(|s| (node.clone(), s)));
            let mut all = lock(&SPEEDS);
            let all = all.get_or_insert_default();
            match speed {
                Some(speed) => drop(all.insert(node.clone(), speed)),
                None => drop(all.remove(node)),
            }
        }
        if let Some(best) = speed::choose(&now, &speeds).filter(|b| *b != group.now) {
            api.select(&group.name, best)?;
            let speed = of(best).unwrap_or_default() as f64 / (1 << 20) as f64;
            journal::info(&tr!(
                "{} 按下载速度改用 {best}（{speed:.1} MB/s）",
                "{} now uses {best} by download speed ({speed:.1} MB/s)",
                group.name
            ));
        }
    }
    Ok(())
}
