//! Installs the kernel, and replaces it with a new release. Tells of new versions of the app.

use crate::journal;
use crate::kernel::{self, CONFIG_FILE, binary};
use crate::settings::{authorize_file, is_authorized};
use anyhow::{Context, bail};
use core_lib::update::{self, AppRelease, Release, Ways};
use std::fs;
use std::path::Path;
use std::sync::Mutex;

/// The bytes that the running download has, and those it will have.
static PROGRESS: Mutex<Option<(u64, u64)>> = Mutex::new(None);

pub fn progress() -> Option<(u64, u64)> {
    *kernel::lock(&PROGRESS)
}

pub fn ways() -> Ways {
    let kernel = kernel::test_entry().ok().filter(|(_, nodes)| !nodes.is_empty()).map(|(entry, _)| entry);
    Ways { kernel }
}

pub fn latest() -> anyhow::Result<Release> {
    update::latest(&ways())
}

pub fn latest_app(installed: &str) -> anyhow::Result<Option<AppRelease>> {
    update::latest_app(&ways(), installed)
}

/// The kernel in use stays as it is until the new one is checked, and comes back when that one
/// does not start.
pub fn install(dir: &Path) -> anyhow::Result<()> {
    let folder = dir.join("update");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder)?;
    let result = latest().and_then(|release| replace(dir, &folder, &release));
    let _ = fs::remove_dir_all(&folder);
    *kernel::lock(&PROGRESS) = None;
    journal::failed("安装内核失败", result).inspect(|()| journal::info("已安装新的内核"))
}

fn replace(dir: &Path, folder: &Path, release: &Release) -> anyhow::Result<()> {
    let current = binary(dir);
    let new = update::download(release, folder, &ways(), |done, of| *kernel::lock(&PROGRESS) = Some((done, of)))?;
    if !current.exists() {
        return fs::rename(&new, &current).context("无法安装内核");
    }
    let config = dir.join(CONFIG_FILE);
    if config.exists()
        && let Some(error) = core_lib::kernel::check(&new, &config)?
    {
        bail!("新内核不接受当前配置，没有更新：{error}");
    }
    if is_authorized(dir) {
        authorize_file(&new)?;
    }

    kernel::replacing(|| put(dir, folder, &new, &current))
}

/// Uses the new kernel, or the one before when that does not start.
fn put(dir: &Path, folder: &Path, new: &Path, current: &Path) -> anyhow::Result<()> {
    let runs = kernel::api().is_ok();
    kernel::stop();
    let old = folder.join("sing-box.old");
    fs::rename(current, &old).context("无法替换内核")?;
    let result = fs::rename(new, current).map_err(Into::into).and_then(|()| start_if(runs, dir));
    if let Err(error) = result {
        fs::rename(&old, current)?;
        start_if(runs, dir)?;
        bail!("新内核无法启动，已换回原来的版本：{error:#}");
    }
    Ok(())
}

fn start_if(runs: bool, dir: &Path) -> anyhow::Result<()> {
    if runs { kernel::start(dir) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Downloads the real release, for a Mac that has no kernel yet.
    #[test]
    #[ignore]
    fn installs_the_first() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(update::installed(&binary(dir.path())).unwrap(), "");
        install(dir.path()).unwrap();
        assert!(!update::installed(&binary(dir.path())).unwrap().is_empty());
        assert!(!dir.path().join("update").exists());
    }
}
