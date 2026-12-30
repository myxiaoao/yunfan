//! The stored subscriptions, changed one at a time. What the user does to them keeps a backup, reaches a
//! running kernel, and is undone when that does not go on with it.

use crate::kernel::{self, STORE_FILE, lock};
use crate::{backups, journal, networks, rules, services, tailscale, updates};
use anyhow::bail;
use core_lib::api::Group;
use core_lib::config::tag_prefix;
use core_lib::parse::Node;
use core_lib::subscription::{self, News, Store, Subscription};
use core_lib::{groups, tr};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

static STORE: Mutex<()> = Mutex::new(());

pub fn load(dir: &Path) -> anyhow::Result<Vec<Subscription>> {
    let _store = lock(&STORE);
    Ok(Store::load(&dir.join(STORE_FILE))?.subscriptions)
}

pub fn change<R>(dir: &Path, f: impl FnOnce(&mut Store) -> anyhow::Result<R>) -> anyhow::Result<R> {
    let _store = lock(&STORE);
    std::fs::create_dir_all(dir)?;
    let path = dir.join(STORE_FILE);
    let mut store = Store::load(&path)?;
    let result = f(&mut store)?;
    store.save(&path)?;
    Ok(result)
}

/// Adds one and downloads it.
pub fn add(dir: &Path, name: &str, url: &str) -> anyhow::Result<()> {
    backups::keep(dir)?;
    put_to_use(dir, || {
        let id = change(dir, |store| Ok(store.add(name, url)?.id.clone()))?;
        update(dir, |s| s.id == id)
    })
}

/// Changes them as the user wants, but for names and addresses, which others know them by: those are for
/// [`edit`].
pub fn change_nodes(dir: &Path, f: impl FnOnce(&mut Store) -> anyhow::Result<()>) -> anyhow::Result<()> {
    backups::keep(dir)?;
    put_to_use(dir, || change_some(dir, f))
}

/// Gives one another name, and with `url` another address, which is then downloaded.
pub fn edit(dir: &Path, id: &str, name: &str, url: Option<&str>) -> anyhow::Result<()> {
    backups::keep(dir)?;
    let before = load(dir)?;
    let (old, new) = change(dir, |store| {
        let now = |store: &Store| {
            let own = store.subscriptions.iter().find(|s| s.id == id);
            own.map(|s| (s.name.clone(), s.url.clone())).unwrap_or_default()
        };
        let old = now(store);
        store.edit(id, name, url)?;
        Ok((old, now(store)))
    })?;
    if old != new {
        follow(dir, &old, &new).inspect_err(|error| {
            let back = change(dir, |store| {
                store.follow_name(&new.0, &old.0);
                bring_back(&mut store.subscriptions, &before, id, error);
                Ok(())
            });
            let _ = journal::failed(&not_back(), back);
        })?;
    }
    if url.is_some() { put_to_use(dir, || update(dir, |s| s.id == id)) } else { Ok(()) }
}

/// Lets all that knows a subscription by its name and address go on with the new ones, or by the old ones
/// after an error.
fn follow(dir: &Path, old: &(String, String), new: &(String, String)) -> anyhow::Result<()> {
    let ((old, old_url), (new, new_url)) = (old, new);
    let mention = |t: &mut Value| {
        if old_url != new_url {
            core_lib::rules::follow_address(t, old_url, new_url)?;
        }
        groups::rename_subscription(t, old, new);
        Ok(())
    };
    // The kernel sees nothing of an address.
    if old == new {
        return rules::change_with(dir, mention, || Ok(()), || Ok(()));
    }
    let (from, to) = (tag_prefix(old), tag_prefix(new));
    let renamed = |member: &str| member.strip_prefix(&from).map(|node| format!("{to}{node}"));
    let again = |g: &Group| renamed(&g.now).map(|member| (g.name.clone(), member));
    services::rename(dir, old, new)?;
    let change = || rules::change_with(dir, mention, || Ok(()), || kernel::apply_choosing(dir, again));
    networks::follow_names(dir, renamed, change).inspect_err(|_| {
        let what = tr!("节点的出口没有改回去", "The exits of nodes could not be changed back");
        let _ = journal::failed(&what, services::rename(dir, new, old));
    })
}

/// Removes one with its nodes.
pub fn remove(dir: &Path, id: &str) -> anyhow::Result<()> {
    change_nodes(dir, |store| {
        store.subscriptions.retain(|s| s.id != id);
        Ok(())
    })
}

/// Puts its nodes in the groups, or takes them out.
pub fn set_enabled(dir: &Path, id: &str, enabled: bool) -> anyhow::Result<()> {
    backups::keep(dir)?;
    put_to_use(dir, || {
        change_one(dir, id, |s| s.enabled = enabled)?;
        Ok(vec![id.to_owned()])
    })
}

/// Sets the minutes between updates; `None` for by hand only.
pub fn set_interval(dir: &Path, id: &str, minutes: Option<u64>) -> anyhow::Result<()> {
    backups::keep(dir)?;
    change_one(dir, id, |s| s.interval = minutes)
}

fn not_back() -> String {
    tr!("订阅没有改回去", "The subscriptions could not be changed back")
}

/// Changes one subscription; one that is gone meanwhile is left alone.
fn change_one(dir: &Path, id: &str, f: impl FnOnce(&mut Subscription)) -> anyhow::Result<()> {
    change(dir, |store| {
        store.subscriptions.iter_mut().find(|s| s.id == id).map(f);
        Ok(())
    })
}

/// Changes them, and gives the ids of those that are not what they were.
pub fn change_some(dir: &Path, f: impl FnOnce(&mut Store) -> anyhow::Result<()>) -> anyhow::Result<Vec<String>> {
    change(dir, |store| {
        let before = store.subscriptions.clone();
        f(store)?;
        let is_in = |all: &[Subscription], s: &Subscription| all.iter().any(|o| o.id == s.id && json!(o) == json!(s));
        let new = store.subscriptions.iter().filter(|s| !is_in(&before, s));
        let mut ids: Vec<String> =
            new.chain(before.iter().filter(|s| !is_in(&store.subscriptions, s))).map(|s| s.id.clone()).collect();
        ids.sort();
        ids.dedup();
        Ok(ids)
    })
}

/// An update by itself waits so long at most.
const PATIENCE: Duration = Duration::from_secs(6 * 60 * 60);
/// Since when one waits.
static WAITS: Mutex<Option<Instant>> = Mutex::new(None);

/// Downloads those whose interval is over; whether it did. New nodes have the kernel load its config again, which
/// throws out whoever works on this Mac from afar: that waits until they are gone.
pub fn update_due(dir: &Path) -> anyhow::Result<bool> {
    if !load(dir)?.iter().any(Subscription::is_due) {
        *lock(&WAITS) = None;
        return Ok(false);
    }
    {
        let mut waits = lock(&WAITS);
        if tailscale::has_visitors(dir) {
            let since = waits.get_or_insert_with(|| {
                journal::info(&tr!(
                    "有 Tailscale 设备连着，等它断开再更新订阅",
                    "A Tailscale device is connected: subscriptions are updated once it is gone"
                ));
                Instant::now()
            });
            if since.elapsed() < PATIENCE {
                return Ok(false);
            }
        }
        *waits = None;
    }
    put_to_use(dir, || update(dir, |s| s.is_due()))?;
    Ok(true)
}

/// Makes a change, which gives the ids of what it was made to, and puts it to use. That is as it was again
/// when the kernel does not go on with it, and what else was changed meanwhile stays.
pub fn put_to_use(dir: &Path, make: impl FnOnce() -> anyhow::Result<Vec<String>>) -> anyhow::Result<()> {
    let before = load(dir)?;
    let ids = make()?;
    kernel::apply(dir).inspect_err(|error| {
        let back = change(dir, |store| {
            for id in &ids {
                bring_back(&mut store.subscriptions, &before, id, error);
            }
            Ok(())
        });
        let _ = journal::failed(&not_back(), back);
    })
}

fn bring_back(all: &mut Vec<Subscription>, before: &[Subscription], id: &str, error: &anyhow::Error) {
    let is_it = |s: &Subscription| s.id == id;
    let (at, was) = (all.iter().position(is_it), before.iter().position(is_it));
    let now = at.map(|at| all.remove(at));
    let Some(was) = was else { return };
    let mut old = before[was].clone();
    // One that was just downloaded has failed, or it would be downloaded again at once.
    if now.is_some_and(|now| now.tried != old.tried) {
        old.apply(Err(anyhow::anyhow!("{error:#}")));
    }
    all.insert(at.unwrap_or(was).min(all.len()), old);
}

/// Why a download is no better than what there was: the kernel takes none of its nodes. Without them the
/// traffic would go directly.
pub fn check(dir: &Path, nodes: &[Node]) -> anyhow::Result<()> {
    let binary = kernel::binary(dir);
    if !binary.exists() || nodes.iter().all(|n| n.outbound.is_err()) {
        return Ok(());
    }
    // One at a time, as the file is the same.
    static CHECK: Mutex<()> = Mutex::new(());
    let _check = lock(&CHECK);
    match core_lib::kernel::refuses_all(&binary, nodes, &dir.join("check.json"))? {
        Some(reason) => {
            bail!(tr!("内核不接受其中的任何节点：{reason}", "The kernel accepts none of the nodes: {reason}"))
        }
        None => Ok(()),
    }
}

/// How many nodes an update changed, for the log; which ones they are is in the subscription.
fn changes(old: &[Node], new: &[Node]) -> String {
    let news = News::of(old, new);
    news.map_or_else(String::new, |n| {
        tr!(
            "：新增 {}，移除 {}，改名 {}",
            ": {} added, {} removed, {} renamed",
            n.added.len(),
            n.removed.len(),
            n.renamed.len()
        )
    })
}

/// Downloads the subscriptions `wanted` picks. Failures are kept in each subscription. Gives their ids.
pub fn update(dir: &Path, wanted: impl Fn(&Subscription) -> bool) -> anyhow::Result<Vec<String>> {
    let subscriptions: Vec<_> = load(dir)?.into_iter().filter(|s| !s.is_manual() && wanted(s)).collect();
    let ways = updates::ways();
    std::thread::scope(|scope| {
        let downloads: Vec<_> =
            subscriptions.iter().map(|s| (s, scope.spawn(|| subscription::fetch(&s.url, &ways)))).collect();
        for (subscription, download) in downloads {
            let result =
                download.join().unwrap_or_else(|_| Err(anyhow::anyhow!(tr!("解析失败", "Could not parse it"))));
            let result = result.and_then(|new| check(dir, &new.nodes).map(|()| new));
            match &result {
                Ok(new) => journal::info(&tr!(
                    "订阅「{}」已更新，{} 个节点{}",
                    "Subscription “{}” updated, {} nodes{}",
                    subscription.name,
                    new.nodes.len(),
                    changes(&subscription.nodes, &new.nodes)
                )),
                Err(e) => journal::warn(&tr!(
                    "订阅「{}」更新失败：{e:#}",
                    "Could not update the subscription “{}”: {e:#}",
                    subscription.name
                )),
            }
            // The user may have given it another address meanwhile.
            change_one(dir, &subscription.id, |s| {
                if s.url == subscription.url {
                    s.apply(result);
                }
            })?;
        }
        anyhow::Ok(())
    })?;
    Ok(subscriptions.into_iter().map(|s| s.id).collect())
}
