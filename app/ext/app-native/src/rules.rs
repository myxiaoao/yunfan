//! Changes of the user's rules, and of all that a backup holds.

use crate::kernel::{Choosing, TEMPLATE_FILE, apply_template, load_template, lock};
use crate::{backups, journal, settings, subscriptions};
use anyhow::bail;
use core_lib::api::Group;
use core_lib::backup::Backup;
use core_lib::rules;
use core_lib::subscription::{now, write_private};
use core_lib::tr;
use serde_json::Value;
use std::path::Path;
use std::sync::Mutex;

const MOST_MINUTES: u64 = 30 * 24 * 60;

static TEMPLATE: Mutex<()> = Mutex::new(());

/// Changes the template and puts it to use, with a backup. One the kernel refuses is undone.
pub fn change(dir: &Path, f: impl FnOnce(&mut Value) -> anyhow::Result<()>) -> anyhow::Result<()> {
    change_choosing(dir, f, |_| None)
}

/// The same for a change after which groups are to use what `again` says, as [`crate::kernel::apply_choosing`] has it.
pub fn change_choosing(
    dir: &Path,
    f: impl FnOnce(&mut Value) -> anyhow::Result<()>,
    again: impl Fn(&Group) -> Option<Choosing>,
) -> anyhow::Result<()> {
    change_with(dir, f, || backups::keep(dir), || apply_template(dir, again))
}

/// Takes out the rules that have ended. No backup: it would only push out those of what the user did.
pub fn expire(dir: &Path) -> anyhow::Result<()> {
    if rules::next_end(&load_template(dir)?).is_none_or(|end| end > now()) {
        return Ok(());
    }
    let mut ended = vec![];
    let expire = |t: &mut Value| rules::expire(t, now()).map(|all| ended = all);
    change_with(dir, expire, || Ok(()), || apply_template(dir, |_| None))?;
    ended.iter().for_each(|rule| journal::info(&tr!("临时规则已到期：「{rule}」", "Temporary rule ended: “{rule}”")));
    Ok(())
}

/// The unix second that is so many minutes from now.
pub fn end_after(minutes: u64) -> anyhow::Result<u64> {
    if !(1..=MOST_MINUTES).contains(&minutes) {
        bail!(tr!("有效期应在 1 分钟到 30 天之间", "The time must be between 1 minute and 30 days"));
    }
    Ok(now() + minutes * 60)
}

/// Changes the template, and puts it to use with `apply`. When that fails it is as it was.
pub fn change_with(
    dir: &Path,
    f: impl FnOnce(&mut Value) -> anyhow::Result<()>,
    keep: impl FnOnce() -> anyhow::Result<()>,
    apply: impl FnOnce() -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    let _template = lock(&TEMPLATE);
    std::fs::create_dir_all(dir)?;
    let is_own = dir.join(TEMPLATE_FILE).exists();
    let before = load_template(dir)?;
    let mut after = before.clone();
    f(&mut after)?;
    keep()?;
    // The template that comes with the app stays that until something in it is changed.
    let put = |template: &Value| if after == before { Ok(()) } else { save(dir, template) };
    put(&after)?;
    let result = apply().inspect_err(|_| {
        let back = if is_own || after == before { put(&before) } else { discard(dir) };
        let _ = journal::failed(&tr!("规则没有改回去", "The rules could not be changed back"), back);
    });
    journal::failed(&tr!("修改没有生效，已撤销", "The change did not work and was undone"), result)
}

/// Goes back to a backup, also when what there is cannot be read any more.
pub fn restore(dir: &Path, wanted: &Backup) -> anyhow::Result<()> {
    let result = backups::set_aside(dir).and_then(|broken| {
        // When nothing is better for it they are where they were.
        replace(dir, |_| Ok((wanted.clone(), ()))).inspect_err(|_| backups::put_back(&broken))
    });
    journal::failed(&tr!("恢复备份失败", "Restoring the backup failed"), result)
        .inspect(|()| journal::info(&tr!("已恢复备份", "Restored the backup")))
}

/// Puts what `f` makes of all there is in its place. What there was is kept as a backup.
pub fn replace<R>(dir: &Path, f: impl FnOnce(Backup) -> anyhow::Result<(Backup, R)>) -> anyhow::Result<R> {
    let _template = lock(&TEMPLATE);
    std::fs::create_dir_all(dir)?;
    let is_own = dir.join(TEMPLATE_FILE).exists();
    let before = backups::current(dir)?;
    let (wanted, result) = f(before.clone())?;
    backups::keep(dir)?;
    let put = |backup: &Backup| {
        save(dir, &backup.template)?;
        subscriptions::change(dir, |store| {
            store.subscriptions = backup.subscriptions.clone();
            Ok(())
        })?;
        backup.settings.as_ref().map_or(Ok(()), |s| settings::restore(dir, s))
    };
    put(&wanted).and_then(|()| apply_template(dir, |_| None)).inspect_err(|_| {
        let back = put(&before).and_then(|()| if is_own { Ok(()) } else { discard(dir) });
        let _ = journal::failed(&tr!("没有回到恢复之前", "Could not go back to before the restore"), back);
    })?;
    Ok(result)
}

fn save(dir: &Path, template: &Value) -> anyhow::Result<()> {
    write_private(&dir.join(TEMPLATE_FILE), &serde_json::to_vec_pretty(template)?)
}

/// Goes back to the template that comes with the app. Written down, it would be the user's own from then on, and
/// not follow the next version.
fn discard(dir: &Path) -> anyhow::Result<()> {
    Ok(std::fs::remove_file(dir.join(TEMPLATE_FILE))?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_first_change_that_fails_leaves_the_rules_that_come_with_the_app() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(TEMPLATE_FILE);
        let change = |apply: fn() -> anyhow::Result<()>| {
            let add = |t: &mut Value| rules::add(t, "domain", "a.example", "DIRECT", "", "");
            change_with(dir.path(), add, || Ok(()), apply)
        };
        assert!(change(|| bail!("refused")).is_err() && !file.exists());
        change(|| Ok(())).unwrap();
        let before = std::fs::read(&file).unwrap();
        assert!(
            change_with(
                dir.path(),
                |t| rules::add(t, "domain", "b.example", "DIRECT", "", ""),
                || Ok(()),
                || bail!("refused")
            )
            .is_err()
        );
        assert_eq!(std::fs::read(&file).unwrap(), before);
    }
}
