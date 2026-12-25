//! Where the nodes come out and which services take visitors from there, as last found.

use crate::kernel::{self, lock};
use anyhow::bail;
use core_lib::services::{self, Found};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

/// Read when it is first needed.
static FOUND: Mutex<Option<HashMap<String, Found>>> = Mutex::new(None);
/// Held while a check runs.
static CHECK: Mutex<()> = Mutex::new(());

/// By the name of the node.
pub fn found(dir: &Path) -> HashMap<String, Found> {
    lock(&FOUND).get_or_insert_with(|| services::load(dir)).clone()
}

/// Checks all nodes, whose results are there one by one.
pub fn check(dir: &Path) -> anyhow::Result<()> {
    let Ok(_check) = CHECK.try_lock() else { bail!("正在检测，请稍后再试") };
    let (entry, nodes) = kernel::test_entry()?;
    let before = found(dir);
    let kept = before.into_iter().filter(|(name, _)| nodes.contains(name)).collect();
    *lock(&FOUND) = Some(kept);
    let indexes: Vec<usize> = (0..nodes.len()).collect();
    services::look_all(&entry, &indexes, |index, found| {
        lock(&FOUND).get_or_insert_default().insert(nodes[index].clone(), found);
    });
    services::save(dir, &found(dir))
}
