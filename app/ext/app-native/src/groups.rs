//! Changes of the policy groups.

use crate::{networks, rules};
use core_lib::api;
use core_lib::groups::{self, Group};
use std::path::Path;

/// Puts `group` in the place of the one named `old`, or adds it. What uses it goes on with its new name, and
/// it with the member it used.
pub fn save(dir: &Path, old: Option<&str>, group: &Group) -> anyhow::Result<()> {
    let Some(old) = old else { return rules::change(dir, |t| groups::save(t, None, group)) };
    let renamed = |name: &str| if name == old { group.name.trim().to_owned() } else { name.to_owned() };
    let again = |g: &api::Group| (g.name == old || g.now == old).then(|| (renamed(&g.name), renamed(&g.now)));
    let follows = |name: &str| (name == old).then(|| renamed(name));
    networks::follow_names(dir, follows, || rules::change_choosing(dir, |t| groups::save(t, Some(old), group), again))
}

/// Lets these groups hold all nodes too. They go on with the member they used.
pub fn add_nodes(dir: &Path, names: &[String]) -> anyhow::Result<()> {
    let again = |g: &api::Group| names.contains(&g.name).then(|| (g.name.clone(), g.now.clone()));
    rules::change_choosing(dir, |t| groups::add_nodes(t, names), again)
}
