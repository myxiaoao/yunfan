//! Replaces the kernel with a new release.

use crate::journal;
use crate::kernel::{self, CONFIG_FILE, binary};
use crate::settings::{authorize_file, is_authorized};
use anyhow::{Context, bail};
use core_lib::update::{self, Release};
use std::fs;
use std::path::Path;

/// The kernel in use stays as it is until the new one is checked, and comes back when that one
/// does not start.
pub fn install(dir: &Path) -> anyhow::Result<()> {
    let folder = dir.join("update");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder)?;
    let result = replace(dir, &folder, &update::latest()?);
    let _ = fs::remove_dir_all(&folder);
    journal::failed("更新内核失败", result).inspect(|()| journal::info("内核已更新"))
}

fn replace(dir: &Path, folder: &Path, release: &Release) -> anyhow::Result<()> {
    let current = binary(dir);
    let new = update::download(release, folder)?;
    let config = dir.join(CONFIG_FILE);
    if config.exists()
        && let Some(error) = core_lib::kernel::check(&new, &config)?
    {
        bail!("新内核不接受当前配置，没有更新：{error}");
    }
    if is_authorized(dir) {
        authorize_file(&new)?;
    }

    let runs = kernel::api().is_ok();
    kernel::stop();
    let old = folder.join("sing-box.old");
    fs::rename(&current, &old).context("无法替换内核")?;
    let result = fs::rename(&new, &current).map_err(Into::into).and_then(|()| start_if(runs, dir));
    if let Err(error) = result {
        fs::rename(&old, &current)?;
        start_if(runs, dir)?;
        bail!("新内核无法启动，已换回原来的版本：{error:#}");
    }
    Ok(())
}

fn start_if(runs: bool, dir: &Path) -> anyhow::Result<()> {
    if runs { kernel::start(dir) } else { Ok(()) }
}
