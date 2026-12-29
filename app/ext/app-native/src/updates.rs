//! Installs the kernel, and replaces it with a new release. Tells of new versions of the app.

use crate::journal;
use crate::kernel::{self, CONFIG_FILE, binary};
use crate::settings::{authorize_file, is_authorized};
use anyhow::{Context, bail};
use core_lib::agent::GUARD;
use core_lib::tr;
use core_lib::update::{self, AppRelease, Release, Ways};
use std::fs;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Mutex;

/// The bytes that the running download has, and those it will have.
static PROGRESS: Mutex<Option<(u64, u64)>> = Mutex::new(None);

pub fn progress() -> Option<(u64, u64)> {
    *kernel::lock(&PROGRESS)
}

pub fn ways() -> Ways {
    Ways { kernel: kernel::test_entry() }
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
    let folder = dir.join(FOLDER);
    clear(dir)?;
    fs::create_dir_all(&folder)?;
    let result = latest().and_then(|release| replace(dir, &folder, &release));
    let result = clear(dir).and(result);
    *kernel::lock(&PROGRESS) = None;
    journal::failed(&tr!("安装内核失败", "Installing the kernel failed"), result)
        .inspect(|()| journal::info(&tr!("已安装新的内核", "Installed the new kernel")))
}

const FOLDER: &str = "update";
/// The kernel in use, while another one is tried.
const OLD: &str = "sing-box.old";

/// Removes what an update left. The kernel there was before is only there as long as the update has not come
/// to its end, and nobody knows whether the new one starts: it comes back.
pub fn clear(dir: &Path) -> anyhow::Result<()> {
    clear_folder(&dir.join(FOLDER), &binary(dir))
}

fn clear_folder(folder: &Path, current: &Path) -> anyhow::Result<()> {
    if folder.join(OLD).exists() {
        fs::rename(folder.join(OLD), current)
            .context(tr!("没有换回原来的内核", "Could not put the old kernel back"))?;
        journal::warn(&tr!(
            "上次更新没有完成，已换回原来的内核",
            "The last update did not finish; the old kernel is back"
        ));
    }
    let _ = fs::remove_dir_all(folder);
    Ok(())
}

fn replace(dir: &Path, folder: &Path, release: &Release) -> anyhow::Result<()> {
    let current = binary(dir);
    let new = update::download(release, folder, &ways(), |done, of| *kernel::lock(&PROGRESS) = Some((done, of)))?;
    if !current.exists() {
        return fs::rename(&new, &current).context(tr!("无法安装内核", "Could not install the kernel"));
    }
    let config = dir.join(CONFIG_FILE);
    if config.exists()
        && let Some(error) = core_lib::kernel::check(&new, &config)?
    {
        bail!(tr!(
            "新内核不接受当前配置，没有更新：{error}",
            "The new kernel does not accept the current config, so it was not updated: {error}"
        ));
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
    let old = folder.join(OLD);
    fs::rename(current, &old).context(tr!("无法替换内核", "Could not replace the kernel"))?;
    let result = fs::rename(new, current).map_err(Into::into).and_then(|()| start_if(runs, dir));
    if let Err(error) = result {
        fs::rename(&old, current)?;
        start_if(runs, dir)?;
        bail!(tr!(
            "新内核无法启动，已换回原来的版本：{error:#}",
            "The new kernel did not start, so the old one is back: {error:#}"
        ));
    }
    fs::remove_file(&old).context(tr!("没有删除原来的内核", "Could not delete the old kernel"))
}

/// Before an update of the app: sees to it that this version comes back when the new one does not open.
pub fn guard_app(dir: &Path, version: &str) -> anyhow::Result<()> {
    let program = std::env::current_exe()?;
    let app = program.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).context("no app")?;
    let copy = core_lib::guard::keep(dir, app, version)?;
    let mut helper = Command::new(copy.join("Contents/Helpers/yunfan"));
    helper.arg(GUARD).arg(dir).arg(app).arg(&copy).arg(std::process::id().to_string());
    // Of its own group, as it has to outlive this one.
    helper.process_group(0).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    Ok(())
}

fn start_if(runs: bool, dir: &Path) -> anyhow::Result<()> {
    // The user may have stopped it meanwhile.
    if runs && kernel::is_wanted() { kernel::run(dir) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_kernel_of_an_update_that_was_cut_off() {
        let dir = tempfile::tempdir().unwrap();
        let (folder, current) = (dir.path().join(FOLDER), dir.path().join("sing-box"));
        for _ in 0..2 {
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join(OLD), "old").unwrap();
            // The second time one is in its place that may not start.
            clear_folder(&folder, &current).unwrap();
            assert_eq!(fs::read(&current).unwrap(), b"old");
            assert!(!folder.exists());
            fs::write(&current, "new").unwrap();
        }
    }

    /// Replaces an older real kernel while it runs, given by `OLD_SING_BOX`, by the latest release.
    #[test]
    #[ignore]
    fn replaces_one_that_runs() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let current = dir.join("sing-box");
        let old = std::env::var("OLD_SING_BOX").unwrap();
        fs::copy(&old, &current).unwrap();
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        crate::rules::change(dir, |t| core_lib::options::set_port(t, port)).unwrap();
        let version = || update::installed(&current).unwrap();
        kernel::start(dir).unwrap();
        let answers = || std::net::TcpStream::connect(("127.0.0.1", port)).is_ok();
        let before = version();
        assert!(answers());

        // One that does not start leaves the old one running.
        let folder = dir.join(FOLDER);
        fs::create_dir_all(&folder).unwrap();
        let broken = folder.join("broken");
        fs::write(&broken, "#!/bin/sh\nexit 1\n").unwrap();
        fs::set_permissions(&broken, fs::metadata(&old).unwrap().permissions()).unwrap();
        kernel::replacing(|| put(dir, &folder, &broken, &current)).unwrap_err();
        assert_eq!((version(), answers()), (before.clone(), true));

        install(dir).unwrap();
        assert!(update::is_newer(&version(), &before) && answers());
        assert!(!folder.exists());
        kernel::halt();
        assert!(!answers());
    }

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
