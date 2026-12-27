//! What the user chose in each group, for as long as no kernel runs. The kernel remembers that by the names of
//! the group and its member, and it cannot be told of new ones while it is stopped.

use crate::journal;
use crate::kernel::{Choosing, lock};
use core_lib::api::Group;
use core_lib::subscription::write_private;
use core_lib::tr;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;

const FILE: &str = "choices.json";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Choices {
    /// The member each group used last.
    now: BTreeMap<String, String>,
    /// The groups whose choice the next kernel has to be told, as one of the names is new to it.
    again: Vec<String>,
}

/// As last seen, until they are in the file.
static SEEN: Mutex<Option<BTreeMap<String, String>>> = Mutex::new(None);

/// Takes note of what the groups of a running kernel use.
pub fn note(groups: &[Group]) {
    let now = groups.iter().filter(|g| g.selectable).map(|g| (g.name.clone(), g.now.clone())).collect();
    *lock(&SEEN) = Some(now);
}

/// Stores what was noted, when it is not what the file has.
pub fn keep(dir: &Path) {
    let Some(now) = lock(&SEEN).take() else { return };
    let known = load(dir);
    if known.now != now {
        save(dir, &Choices { now, ..known });
    }
}

/// Lets the next kernel choose again what `again` says, as one that runs would do at once.
pub fn later(dir: &Path, again: impl Fn(&Group) -> Option<Choosing>) {
    keep(dir);
    let mut choices = load(dir);
    let mut changed = false;
    for (name, now) in std::mem::take(&mut choices.now) {
        let group = Group { name: name.clone(), selectable: true, now: now.clone(), members: vec![] };
        let is_waiting = choices.again.contains(&name);
        choices.again.retain(|n| *n != name);
        let choosing = again(&group);
        changed |= choosing.is_some();
        let is_new = choosing.is_some();
        let (name, now) = choosing.unwrap_or((name, now));
        if is_new || is_waiting {
            choices.again.push(name.clone());
        }
        choices.now.insert(name, now);
    }
    if changed {
        save(dir, &choices);
    }
}

/// What the kernel that has just started is to choose.
pub fn waiting(dir: &Path) -> Vec<Choosing> {
    let choices = load(dir);
    choices.again.iter().filter_map(|name| Some((name.clone(), choices.now.get(name)?.clone()))).collect()
}

/// It has.
pub fn done(dir: &Path) {
    save(dir, &Choices { again: vec![], ..load(dir) });
}

fn load(dir: &Path) -> Choices {
    std::fs::read(dir.join(FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn save(dir: &Path, choices: &Choices) {
    let result = serde_json::to_vec(choices).map_err(Into::into).and_then(|b| write_private(&dir.join(FILE), &b));
    let _ = journal::failed(&tr!("没有记下选中的节点", "Could not note the chosen nodes"), result);
}
