//! Notes in the app's own log.

use core_lib::journal;
use core_lib::language::Choice;
use core_lib::tr;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The app's folder. Tests have none, and note nothing.
static FOLDER: OnceLock<PathBuf> = OnceLock::new();

pub fn open(dir: &Path) {
    let mut is_first = false;
    FOLDER.get_or_init(|| {
        is_first = true;
        // Before anything is said.
        Choice::saved(dir).apply();
        dir.to_owned()
    });
    // What went before it and has no end was cut off.
    if is_first {
        let version = env!("CARGO_PKG_VERSION");
        info(&tr!("云帆 {version} 已打开", "Yunfan {version} opened"));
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
    result.inspect_err(|e| add("ERROR", &tr!("{what}：{e:#}", "{what}: {e:#}")))
}

fn add(level: &str, what: &str) {
    // What cannot be noted is no reason to stop.
    let _ = FOLDER.get().map(|dir| journal::add(dir, level, what));
}
