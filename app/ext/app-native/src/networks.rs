//! Changes the mode and the main group's member with the network, and back when this Mac leaves it.

use crate::journal;
use crate::kernel::{self, lock};
use core_lib::api::Api;
use core_lib::networks::{self, Network};
use core_lib::subscription::write_private;
use serde::{Deserialize, Serialize};
use std::net::Ipv4Addr;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The group whose member a network can change.
pub const MAIN: &str = "PROXY";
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

/// The addresses of this Mac at the last look, and when that was.
static LOOKED: Mutex<Option<(Vec<Ipv4Addr>, Instant)>> = Mutex::new(None);
/// Held while the change is made or undone.
static TURN: Mutex<()> = Mutex::new(());

/// Looks again soon, after the user changed what they want.
pub fn look_again() {
    *lock(&LOOKED) = None;
}

/// To be called often while a kernel runs: it looks when the network may be another.
pub fn follow(dir: &Path) {
    let addresses = core_lib::lan::addresses();
    let mut looked = lock(&LOOKED);
    let is_same = looked.as_ref().is_some_and(|(before, at)| *before == addresses && at.elapsed() < EVERY);
    if is_same || addresses.is_empty() {
        return;
    }
    *looked = Some((addresses, Instant::now()));
    let dir = dir.to_owned();
    std::thread::spawn(move || {
        let _ = journal::failed("更换局域网 DNS 失败", kernel::follow_router(&dir));
        // Without a router's address there is no telling; the next look may.
        let Some(router) = networks::router() else { return };
        let _ = journal::failed("按网络切换失败", kernel::api().and_then(|api| turn(&dir, &api, &router)));
    });
}

fn load(dir: &Path) -> Option<Change> {
    serde_json::from_slice(&std::fs::read(dir.join(FILE)).ok()?).ok()
}

fn now(api: &Api) -> anyhow::Result<Choice> {
    let main = api.groups()?.into_iter().find(|g| g.name == MAIN);
    Ok(Choice { mode: api.mode()?, member: main.map(|g| g.now).unwrap_or_default() })
}

/// Whether the main group has this member now: without a node it does without some.
fn has(api: &Api, member: &str) -> anyhow::Result<bool> {
    Ok(api.groups()?.iter().any(|g| g.name == MAIN && g.members.iter().any(|m| m == member)))
}

fn note(dir: &Path, change: &Change) -> anyhow::Result<()> {
    write_private(&dir.join(FILE), &serde_json::to_vec(change)?)
}

/// Undoes what was changed for another network, and changes what the user wants on this one. What they
/// chose by hand meanwhile stays.
fn turn(dir: &Path, api: &Api, router: &str) -> anyhow::Result<()> {
    let _turn = lock(&TURN);
    let wanted = networks::list(&kernel::load_template(dir)?).into_iter().find(|n| n.router == router);
    let made = load(dir);
    if made.as_ref().map(|c| &c.network) == wanted.as_ref() {
        return made.map_or(Ok(()), |change| catch_up(dir, api, change));
    }
    if let Some(Change { network, before, after }) = made {
        let current = now(api)?;
        let back = |before: &str, after: &str, now: &str| (now == after && before != after).then(|| before.to_owned());
        let mode = back(&before.mode, &after.mode, &current.mode);
        let mut member = back(&before.member, &after.member, &current.member);
        // A node that is gone by now must not keep the mode from going back.
        if let Some(wanted) = &member
            && !has(api, wanted)?
        {
            member = None;
        }
        put(api, mode.as_deref(), member.as_deref())?;
        std::fs::remove_file(dir.join(FILE))?;
        journal::info(&format!("离开网络「{}」，恢复原来的模式和线路", network.name));
    }
    let Some(network) = wanted else { return Ok(()) };
    let before = now(api)?;
    let pick = |wanted: &str| Some(wanted.to_owned()).filter(|w| !w.is_empty());
    let (mode, mut member) = (pick(&network.mode), pick(&network.outbound));
    if let Some(wanted) = &member
        && !has(api, wanted)?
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
        format!("，线路「{}」可用后再切换", network.outbound)
    } else {
        "，已按设置切换".into()
    };
    let what = format!("进入网络「{}」{done}", network.name);
    let change = Change { network, before: before.clone(), after };
    note(dir, &change)?;
    let changed = |new: Option<String>, old: &str| new.filter(|n| n != old);
    put(api, changed(mode, &before.mode).as_deref(), changed(member, &before.member).as_deref())?;
    journal::info(&what);
    Ok(())
}

/// Chooses the member that the main group did not have as this Mac came to the network, once it does.
fn catch_up(dir: &Path, api: &Api, mut change: Change) -> anyhow::Result<()> {
    let member = change.network.outbound.clone();
    if member.is_empty() || member == change.after.member || !has(api, &member)? {
        return Ok(());
    }
    // What there was meanwhile was none of the user's choice.
    change.before.member = now(api)?.member;
    change.after.member = member.clone();
    note(dir, &change)?;
    put(api, None, Some(&member))
}

fn put(api: &Api, mode: Option<&str>, member: Option<&str>) -> anyhow::Result<()> {
    if let Some(member) = member {
        api.select(MAIN, member)?;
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
