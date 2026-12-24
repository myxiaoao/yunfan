//! The stored subscriptions, changed one at a time.

use crate::kernel::{STORE_FILE, lock};
use core_lib::subscription::{self, Store, Subscription};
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

/// Downloads the subscriptions `wanted` picks. Failures are kept in each subscription.
pub fn update(dir: &Path, wanted: impl Fn(&Subscription) -> bool) -> anyhow::Result<bool> {
    let subscriptions: Vec<_> = load(dir)?.into_iter().filter(|s| !s.is_manual() && wanted(s)).collect();
    std::thread::scope(|scope| {
        let downloads: Vec<_> =
            subscriptions.iter().map(|s| (&s.id, scope.spawn(|| subscription::fetch(&s.url)))).collect();
        for (id, download) in downloads {
            let result = download.join().unwrap_or_else(|_| Err(anyhow::anyhow!("解析失败")));
            edit(dir, id, |s| s.apply(result))?;
        }
        anyhow::Ok(())
    })?;
    Ok(!subscriptions.is_empty())
}
