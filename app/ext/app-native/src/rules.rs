//! Changes of the user's rules, and of all that a backup holds.

use crate::kernel::{TEMPLATE_FILE, apply_template, load_template, lock};
use crate::{backups, journal, settings, subscriptions};
use core_lib::backup::Backup;
use core_lib::groups;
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
    let result = apply_template(dir).inspect_err(|_| {
        let _ = save(dir, &before);
    });
    journal::failed("修改没有生效，已撤销", result)
}

/// Goes back to a backup.
pub fn restore(dir: &Path, wanted: &Backup) -> anyhow::Result<()> {
    journal::failed("恢复备份失败", replace(dir, wanted)).inspect(|()| journal::info("已恢复备份"))
}

/// Puts `wanted` in the place of what there is, which is kept as a backup itself.
pub fn replace(dir: &Path, wanted: &Backup) -> anyhow::Result<()> {
    let _template = lock(&TEMPLATE);
    std::fs::create_dir_all(dir)?;
    let before = backups::current(dir)?;
    backups::keep(dir)?;
    let put = |backup: &Backup| {
        save(dir, &backup.template)?;
        subscriptions::change(dir, |store| {
            store.subscriptions = backup.subscriptions.clone();
            Ok(())
        })?;
        backup.settings.as_ref().map_or(Ok(()), |s| settings::restore(dir, s))
    };
    put(wanted).and_then(|()| apply_template(dir)).inspect_err(|_| {
        let _ = put(&before);
    })
}

/// Lets the groups follow a subscription's new name. The caller puts it to use.
pub fn follow_subscription(dir: &Path, old: &str, new: &str) -> anyhow::Result<()> {
    let _template = lock(&TEMPLATE);
    let mut template = load_template(dir)?;
    if groups::rename_subscription(&mut template, old, new) { save(dir, &template) } else { Ok(()) }
}

fn save(dir: &Path, template: &Value) -> anyhow::Result<()> {
    write_private(&dir.join(TEMPLATE_FILE), &serde_json::to_vec_pretty(template)?)
}
