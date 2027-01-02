//! Brings files that devices of the Tailscale network send to this Mac into the Downloads folder.

use crate::{journal, kernel, tailscale};
use anyhow::Context;
use core_lib::taildrop::{self, Received};
use core_lib::tr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// What could not be saved is big, or the folder is closed to the app: neither changes soon.
const AGAIN: Duration = Duration::from_secs(10 * 60);

/// A file that came, and where it is now.
#[derive(Debug)]
pub struct Arrival {
    pub file: Received,
    pub saved: anyhow::Result<PathBuf>,
}

/// Those that nobody was told of.
static ARRIVED: Mutex<Vec<Arrival>> = Mutex::new(vec![]);
/// The last ones that somebody was told of, by where they are.
static SHOWN: Mutex<Vec<PathBuf>> = Mutex::new(vec![]);
/// Those that could not be saved, and when they were tried.
static STUCK: Mutex<Vec<(Received, Instant)>> = Mutex::new(vec![]);
/// Two at once would bring the same file twice.
static BRINGING: Mutex<()> = Mutex::new(());

/// Brings all that wait, next to what the caller does.
pub fn bring(dir: &Path) {
    let dir = dir.to_owned();
    std::thread::spawn(move || {
        let _bringing = kernel::lock(&BRINGING);
        bring_to(&dir, &folder()?)
    });
}

fn bring_to(dir: &Path, folder: &Path) -> anyhow::Result<()> {
    let (binary, api) = (kernel::binary(dir), tailscale::client(dir, kernel::api()?)?);
    let mut count = 0;
    for file in taildrop::list(&binary, &api)? {
        let last = kernel::lock(&STUCK).iter().find(|(f, _)| *f == file).map(|(_, at)| *at);
        if last.is_some_and(|at| at.elapsed() < AGAIN) {
            continue;
        }
        let saved = taildrop::save(&binary, &api, &file, folder);
        kernel::lock(&STUCK).retain(|(f, _)| *f != file);
        match &saved {
            Ok(_) => count += 1,
            Err(e) => {
                kernel::lock(&STUCK).push((file.clone(), Instant::now()));
                // It is told of once.
                if last.is_some() {
                    continue;
                }
                journal::warn(&tr!(
                    "没能保存 Tailscale 设备发来的文件：{e:#}",
                    "Could not save a file from a Tailscale device: {e:#}"
                ));
            }
        }
        kernel::lock(&ARRIVED).push(Arrival { file, saved });
    }
    // The log goes into reports, so it has no names of files.
    if count > 0 {
        journal::info(&tr!(
            "收到 Tailscale 设备发来的 {count} 个文件，已存到“下载”",
            "Files from Tailscale devices, now in Downloads: {count}"
        ));
    }
    Ok(())
}

/// The files that came since the last time.
pub fn arrived() -> Vec<Arrival> {
    let all = std::mem::take(&mut *kernel::lock(&ARRIVED));
    let saved: Vec<PathBuf> = all.iter().filter_map(|a| a.saved.as_ref().ok().cloned()).collect();
    if !saved.is_empty() {
        *kernel::lock(&SHOWN) = saved;
    }
    all
}

fn folder() -> anyhow::Result<PathBuf> {
    let home = std::env::var_os("HOME").context(tr!("没有 HOME", "HOME is not set"))?;
    Ok(Path::new(&home).join("Downloads"))
}

/// Shows the last files in the Finder, or the folder when they are not there any more.
pub fn show() -> anyhow::Result<()> {
    let files: Vec<PathBuf> = kernel::lock(&SHOWN).iter().filter(|path| path.exists()).cloned().collect();
    let mut open = Command::new("/usr/bin/open");
    if files.is_empty() {
        open.arg(folder()?)
    } else {
        open.arg("-R").args(files)
    };
    open.status()?;
    Ok(())
}
