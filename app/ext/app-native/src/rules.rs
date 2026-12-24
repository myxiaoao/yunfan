//! Changes of the user's rules, and of all that a backup holds.

use crate::kernel::{TEMPLATE_FILE, apply_template, load_template, lock};
use crate::{backups, subscriptions};
use core_lib::backup::Backup;
use core_lib::subscription::write_private;
use serde_json::Value;
use std::path::Path;
use std::sync::Mutex;

static TEMPLATE: Mutex<()> = Mutex::new(());

/// Changes the template and puts it to use. One the kernel refuses is undone.
pub fn change(dir: &Path, f: impl FnOnce(&mut Value) -> anyhow::Result<()>) -> anyhow::Result<()> {
    let _template = lock(&TEMPLATE);
    std::fs::create_dir_all(dir)?;
    let before = load_template(dir)?;
    let mut after = before.clone();
    f(&mut after)?;
    backups::keep(dir)?;
    save(dir, &after)?;
    apply_template(dir).inspect_err(|_| {
        let _ = save(dir, &before);
    })
}

/// Puts a backup in the place of what there is, which is kept as one itself.
pub fn restore(dir: &Path, wanted: &Backup) -> anyhow::Result<()> {
    let _template = lock(&TEMPLATE);
    std::fs::create_dir_all(dir)?;
    let before = backups::current(dir)?;
    backups::keep(dir)?;
    let put = |backup: &Backup| {
        save(dir, &backup.template)?;
        subscriptions::change(dir, |store| {
            store.subscriptions = backup.subscriptions.clone();
            Ok(())
        })
    };
    put(wanted).and_then(|()| apply_template(dir)).inspect_err(|_| {
        let _ = put(&before);
    })
}

fn save(dir: &Path, template: &Value) -> anyhow::Result<()> {
    write_private(&dir.join(TEMPLATE_FILE), &serde_json::to_vec_pretty(template)?)
}
