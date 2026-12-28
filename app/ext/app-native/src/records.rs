//! What the app counts while the kernel runs: how often each rule is met, and the traffic.

use crate::kernel::lock;
use core_lib::api::Snapshot;
use core_lib::hits::Hits;
use core_lib::sites::Sites;
use core_lib::traffic::{KEPT_DAYS, Traffic, date};
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// All of it is written each time, which is a lot after some weeks. Only a crash loses what came since.
const SAVE_EVERY: Duration = Duration::from_secs(5 * 60);

pub struct Records {
    pub hits: Hits,
    pub traffic: Traffic,
    /// Never stored.
    pub sites: Sites,
    saved: Instant,
}

/// Read when they are first needed.
static RECORDS: Mutex<Option<Records>> = Mutex::new(None);

pub fn with<R>(dir: &Path, f: impl FnOnce(&mut Records) -> R) -> R {
    let mut records = lock(&RECORDS);
    f(records.get_or_insert_with(|| Records {
        hits: Hits::load(dir),
        traffic: Traffic::load(dir).kept(&date(KEPT_DAYS as u32 - 1)),
        sites: Sites::default(),
        saved: Instant::now(),
    }))
}

/// Takes in the traffic since the last snapshot. All is stored now and then.
pub fn add(dir: &Path, snapshot: &Snapshot, is_device: impl Fn(&str) -> bool) {
    let is_time = with(dir, |r| {
        r.traffic.add(&date(0), snapshot);
        r.sites.add(&date(0), &snapshot.moved_to);
        r.traffic.add_devices(&date(0), snapshot.moved_from.iter().filter(|(from, _)| is_device(from)));
        r.saved.elapsed() > SAVE_EVERY
    });
    if is_time {
        save(dir);
    }
}

/// Stores them, when there are any.
pub fn save(dir: &Path) {
    if let Some(records) = lock(&RECORDS).as_mut() {
        // Only counts are lost, which is no reason to stop anything.
        let _ = records.hits.save(dir).and_then(|()| records.traffic.save(dir));
        records.saved = Instant::now();
    }
}
