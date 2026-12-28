//! Changes the mode and the main group's member with the network, and back when this Mac leaves it.

use crate::journal;
use crate::kernel::{self, lock};
use core_lib::api::Api;
use core_lib::networks::{self, Network};
use core_lib::subscription::write_private;
use core_lib::tr;
use core_lib::{groups, rules};
use serde::{Deserialize, Serialize};
use std::net::IpAddr;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

/// The group whose member a network can change, as it comes with the app.
pub const MAIN: &str = "PROXY";

/// The same by the name it has now: the user may have given it another.
pub fn main_group(dir: &Path) -> anyhow::Result<String> {
    let template = kernel::load_template(dir)?;
    let is_there = groups::list(&template).iter().any(|g| g.name == MAIN);
    let main = if is_there { None } else { rules::global(&template) };
    Ok(main.unwrap_or_else(|| MAIN.to_owned()))
}
/// What was changed is kept over a restart, as the kernel keeps the change too.
const FILE: &str = "network.json";
/// Another network can have the same address for this Mac.
const EVERY: Duration = Duration::from_secs(30);

/// The mode, and the member of the main group.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Choice {
    mode: String,
    member: String,
}

/// A change that was made for a network.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Change {
    network: Network,
    /// What there was before, and what it was changed to.
    before: Choice,
    after: Choice,
}

/// A network whose router does not show is another one after this many looks: right after this Mac comes to
/// one it does not show yet.
const UNKNOWN_LOOKS: u32 = 3;

/// The addresses of this Mac at the last look, and when that was.
static LOOKED: Mutex<Option<(Vec<IpAddr>, Instant)>> = Mutex::new(None);
/// The looks in a row that found no router.
static UNKNOWN: AtomicU32 = AtomicU32::new(0);
/// Held while the change is made or undone.
static TURN: Mutex<()> = Mutex::new(());

/// Lets what is noted of a change for a network go on with other names while `change` makes them. `renamed`
/// gives the new name of a member. After an error the names are the ones before.
pub fn follow_names(
    dir: &Path,
    renamed: impl Fn(&str) -> Option<String>,
    change: impl FnOnce() -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    let _turn = lock(&TURN);
    let Some(before) = load(dir) else { return change() };
    let mut after = before.clone();
    for name in [&mut after.network.outbound, &mut after.before.member, &mut after.after.member] {
        if let Some(new) = renamed(name) {
            *name = new;
        }
    }
    if after == before {
        return change();
    }
    note(dir, &after)?;
    change().inspect_err(|_| {
        let what = tr!("按网络切换的记录没有改回去", "The note of the network could not be changed back");
        let _ = journal::failed(&what, note(dir, &before));
    })
}

/// Looks again soon, after the user changed what they want.
pub fn look_again() {
    *lock(&LOOKED) = None;
}

/// To be called often while a kernel runs: it looks when the network may be another.
pub fn follow(dir: &Path) {
    let addresses = core_lib::lan::all_addresses();
    let mut looked = lock(&LOOKED);
    let is_same = looked.as_ref().is_some_and(|(before, at)| *before == addresses && at.elapsed() < EVERY);
    if is_same || addresses.is_empty() {
        return;
    }
    *looked = Some((addresses, Instant::now()));
    let dir = dir.to_owned();
    std::thread::spawn(move || {
        let _ = journal::failed(
            &tr!("更换局域网 DNS 失败", "Could not change the LAN DNS server"),
            kernel::follow_router(&dir),
        );
        // Without any there is nothing to look for, twice a minute all day.
        let has_any = kernel::load_template(&dir).is_ok_and(|t| !networks::list(&t).is_empty());
        if !has_any && load(&dir).is_none() {
            return;
        }
        let router = match networks::router() {
            Some(router) => {
                UNKNOWN.store(0, Ordering::Relaxed);
                router
            }
            // None of the user's networks, and so the one before is left.
            None if UNKNOWN.fetch_add(1, Ordering::Relaxed) + 1 >= UNKNOWN_LOOKS => String::new(),
            None => return,
        };
        let _ = journal::failed(
            &tr!("按网络切换失败", "Could not switch by network"),
            kernel::api().and_then(|api| turn(&dir, &api, &router)),
        );
    });
}

fn load(dir: &Path) -> Option<Change> {
    serde_json::from_slice(&std::fs::read(dir.join(FILE)).ok()?).ok()
}

fn now(api: &Api, main: &str) -> anyhow::Result<Choice> {
    let main = api.groups()?.into_iter().find(|g| g.name == main);
    Ok(Choice { mode: api.mode()?, member: main.map(|g| g.now).unwrap_or_default() })
}

/// Whether the main group has this member now: without a node it does without some.
fn has(api: &Api, main: &str, member: &str) -> anyhow::Result<bool> {
    Ok(api.groups()?.iter().any(|g| g.name == main && g.members.iter().any(|m| m == member)))
}

fn note(dir: &Path, change: &Change) -> anyhow::Result<()> {
    write_private(&dir.join(FILE), &serde_json::to_vec(change)?)
}

/// Undoes what was changed for another network, and changes what the user wants on this one. What they
/// chose by hand meanwhile stays.
fn turn(dir: &Path, api: &Api, router: &str) -> anyhow::Result<()> {
    let _turn = lock(&TURN);
    let main = &main_group(dir)?;
    let wanted = networks::list(&kernel::load_template(dir)?).into_iter().find(|n| n.router == router);
    let made = load(dir);
    if made.as_ref().map(|c| &c.network) == wanted.as_ref() {
        return made.map_or(Ok(()), |change| catch_up(dir, api, main, change));
    }
    if let Some(Change { network, before, after }) = made {
        let current = now(api, main)?;
        let back = |before: &str, after: &str, now: &str| (now == after && before != after).then(|| before.to_owned());
        let mode = back(&before.mode, &after.mode, &current.mode);
        let mut member = back(&before.member, &after.member, &current.member);
        // A node that is gone by now must not keep the mode from going back.
        if let Some(wanted) = &member
            && !has(api, main, wanted)?
        {
            member = None;
        }
        put(api, main, mode.as_deref(), member.as_deref())?;
        std::fs::remove_file(dir.join(FILE))?;
        journal::info(&tr!(
            "离开网络「{}」，恢复原来的模式和线路",
            "Left the network “{}”; back to the original mode and route",
            network.name
        ));
    }
    let Some(network) = wanted else { return Ok(()) };
    let before = now(api, main)?;
    let pick = |wanted: &str| Some(wanted.to_owned()).filter(|w| !w.is_empty());
    let (mode, mut member) = (pick(&network.mode), pick(&network.outbound));
    if let Some(wanted) = &member
        && !has(api, main, wanted)?
    {
        member = None;
    }
    // Noted first: one that is made and not noted could not be undone.
    let after = Choice {
        mode: mode.clone().unwrap_or_else(|| before.mode.clone()),
        member: member.clone().unwrap_or_else(|| before.member.clone()),
    };
    let waits = member.is_none() && !network.outbound.is_empty();
    let done = if waits {
        tr!("，线路「{}」可用后再切换", "; will switch once the route “{}” is available", network.outbound)
    } else {
        tr!("，已按设置切换", "; switched as set")
    };
    let what = tr!("进入网络「{}」{done}", "Joined the network “{}”{done}", network.name);
    let change = Change { network, before: before.clone(), after };
    note(dir, &change)?;
    let changed = |new: Option<String>, old: &str| new.filter(|n| n != old);
    let (mode, member) = (changed(mode, &before.mode), changed(member, &before.member));
    put(api, main, mode.as_deref(), member.as_deref()).inspect_err(|_| {
        // Not half of it, and the next look tries again.
        let back = put(api, main, mode.map(|_| before.mode.as_str()), member.map(|_| before.member.as_str()));
        // Without that the note stays, by which leaving the network makes up for it.
        let _ = back.and_then(|()| Ok(std::fs::remove_file(dir.join(FILE))?));
    })?;
    journal::info(&what);
    Ok(())
}

/// Chooses the member that the main group did not have as this Mac came to the network, once it does.
fn catch_up(dir: &Path, api: &Api, main: &str, mut change: Change) -> anyhow::Result<()> {
    let member = change.network.outbound.clone();
    if member.is_empty() || member == change.after.member || !has(api, main, &member)? {
        return Ok(());
    }
    // What there was meanwhile was none of the user's choice.
    let noted = change.clone();
    change.before.member = now(api, main)?.member;
    change.after.member = member.clone();
    note(dir, &change)?;
    put(api, main, None, Some(&member)).inspect_err(|_| drop(note(dir, &noted)))
}

fn put(api: &Api, main: &str, mode: Option<&str>, member: Option<&str>) -> anyhow::Result<()> {
    if let Some(member) = member {
        api.select(main, member)?;
    }
    if let Some(mode) = mode {
        api.set_mode(mode)?;
        api.close(None)?;
    }
    Ok(())
}

/// For the test of a running kernel.
#[cfg(test)]
pub fn enter(dir: &Path, router: &str) {
    turn(dir, &kernel::api().unwrap(), router).unwrap();
}
