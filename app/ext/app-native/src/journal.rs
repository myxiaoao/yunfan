//! Notes in the app's own log.

use core_lib::journal;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The app's folder. Tests have none, and note nothing.
static FOLDER: OnceLock<PathBuf> = OnceLock::new();

pub fn open(dir: &Path) {
    let mut is_first = false;
    FOLDER.get_or_init(|| {
        is_first = true;
        dir.to_owned()
    });
    // What went before it and has no end was cut off.
    if is_first {
        info(concat!("云帆 ", env!("CARGO_PKG_VERSION"), " 已打开"));
    }
}

pub fn info(what: &str) {
    add("INFO", what);
}

pub fn warn(what: &str) {
    add("WARN", what);
}

/// Notes why `what` failed, and hands the result on.
pub fn failed<T>(what: &str, result: anyhow::Result<T>) -> anyhow::Result<T> {
    result.inspect_err(|e| add("ERROR", &format!("{what}：{e:#}")))
}

fn add(level: &str, what: &str) {
    // What cannot be noted is no reason to stop.
    let _ = FOLDER.get().map(|dir| journal::add(dir, level, what));
}
