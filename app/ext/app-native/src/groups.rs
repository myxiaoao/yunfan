//! Changes of the policy groups.

use crate::{kernel, rules};
use core_lib::groups::{self, Group};
use std::path::Path;

/// Puts `group` in the place of the one named `old`, or adds it. The kernel remembers by name what
/// each group uses, so after a new name the choices are made again.
pub fn save(dir: &Path, old: Option<&str>, group: &Group) -> anyhow::Result<()> {
    let before = kernel::api().and_then(|a| a.groups()).unwrap_or_default();
    rules::change(dir, |t| groups::save(t, old, group))?;
    let new = group.name.trim();
    let Some(old) = old.filter(|old| *old != new) else { return Ok(()) };
    let renamed = |name: &str| if name == old { new.to_owned() } else { name.to_owned() };
    for g in before.iter().filter(|g| g.selectable && (g.name == old || g.now == old)) {
        // One that is no longer a member, or no longer the user's to choose, stays as the kernel has it.
        let _ = kernel::api()?.select(&renamed(&g.name), &renamed(&g.now));
    }
    Ok(())
}

/// Lets these groups hold all nodes too. The kernel remembers a node that one of them used before it was
/// without nodes, and would go back to it, so what they use now is chosen again.
pub fn add_nodes(dir: &Path, names: &[String]) -> anyhow::Result<()> {
    let before = kernel::api().and_then(|a| a.groups()).unwrap_or_default();
    rules::change(dir, |t| groups::add_nodes(t, names))?;
    for g in before.iter().filter(|g| g.selectable && names.contains(&g.name)) {
        kernel::api()?.select(&g.name, &g.now)?;
    }
    Ok(())
}
