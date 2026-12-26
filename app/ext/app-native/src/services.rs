//! Where the nodes come out and which services take visitors from there, as last found.

use crate::journal;
use crate::kernel::{self, lock};
use anyhow::bail;
use core_lib::config::tag_prefix;
use core_lib::groups::{self, Place, Places};
use core_lib::services::{self, Answer, Found};
use core_lib::tr;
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

/// Where each node comes out that has a place.
pub fn places(dir: &Path) -> Places {
    found(dir).into_iter().filter(|(_, f)| !f.country.is_empty()).map(|(name, f)| (name, place(f))).collect()
}

fn place(found: Found) -> Place {
    let works = found.services.into_iter().filter(|(_, answer)| *answer == Answer::Works);
    Place { country: found.country, services: works.map(|(name, _)| name).collect() }
}

/// Follows a subscription's new name, which its nodes have in theirs.
pub fn rename(dir: &Path, old: &str, new: &str) -> anyhow::Result<()> {
    let (old, new) = (tag_prefix(old), tag_prefix(new));
    let renamed = |name: String| name.strip_prefix(&old).map(|node| format!("{new}{node}")).unwrap_or(name);
    let all = found(dir).into_iter().map(|(name, f)| (renamed(name), f)).collect();
    services::save(dir, &all)?;
    *lock(&FOUND) = Some(all);
    Ok(())
}

/// Checks all nodes, whose results are there one by one.
pub fn check(dir: &Path) -> anyhow::Result<()> {
    let Ok(_check) = CHECK.try_lock() else {
        bail!(tr!("正在检测，请稍后再试", "A check is running. Try again later"))
    };
    let (entry, nodes) = kernel::test_entry()?;
    let before = found(dir);
    let kept = before.into_iter().filter(|(name, _)| nodes.contains(name)).collect();
    *lock(&FOUND) = Some(kept);
    let indexes: Vec<usize> = (0..nodes.len()).collect();
    services::look_all(&entry, &indexes, |index, found| {
        // Under another config the places are those of others.
        if !kernel::is_current(&nodes) {
            return;
        }
        let mut all = lock(&FOUND);
        let all = all.get_or_insert_default();
        let found = found.or(all.remove(&nodes[index]));
        all.insert(nodes[index].clone(), found);
    });
    services::save(dir, &found(dir))?;
    journal::info(&tr!("检测了 {} 个节点的出口和服务", "Checked exits and services of {} nodes", nodes.len()));
    // One that comes out elsewhere now changes the group. The same config leaves the kernel alone.
    if groups::uses_places(&kernel::load_template(dir)?) { kernel::apply(dir) } else { Ok(()) }
}
