//! The stored subscriptions, changed one at a time.

use crate::kernel::{self, STORE_FILE, lock};
use crate::{journal, updates};
use anyhow::bail;
use core_lib::parse::Node;
use core_lib::subscription::{self, News, Store, Subscription};
use core_lib::tr;
use serde_json::json;
use std::path::Path;
use std::sync::Mutex;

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

/// Changes one subscription; one that is gone meanwhile is left alone.
pub fn edit(dir: &Path, id: &str, f: impl FnOnce(&mut Subscription)) -> anyhow::Result<()> {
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
        let _ = journal::failed(&tr!("订阅没有改回去", "The subscriptions could not be changed back"), back);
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
            edit(dir, &subscription.id, |s| {
                if s.url == subscription.url {
                    s.apply(result);
                }
            })?;
        }
        anyhow::Ok(())
    })?;
    Ok(subscriptions.into_iter().map(|s| s.id).collect())
}
