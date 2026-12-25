//! The app's own log: what it did, and what went wrong. Its lines are as the kernel writes them.

use crate::log::{self, Line};
use anyhow::Result;
use std::ffi::CStr;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

pub(crate) const FILE: &str = "app.log";
const MAX_SIZE: u64 = 1 << 20;

/// Adds a line. `level` is `INFO`, `WARN` or `ERROR`.
pub fn add(dir: &Path, level: &str, message: &str) -> Result<()> {
    let path = dir.join(FILE);
    if fs::metadata(&path).is_ok_and(|m| m.len() > MAX_SIZE) {
        fs::write(&path, log::end_of(&path, MAX_SIZE / 2)?)?;
    }
    let message = log::hide(message).replace(['\n', '\r'], " ");
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    // In one piece, as other threads write too.
    Ok(file.write_all(format!("{} {level} {message}\n", now()).as_bytes())?)
}

/// The last lines, oldest first.
pub fn tail(dir: &Path, limit: usize) -> Result<Vec<Line>> {
    Ok(log::last(&log::end_of(&dir.join(FILE), MAX_SIZE)?, limit))
}

/// `+0800 2026-01-02 03:04:05`, here and now.
fn now() -> String {
    let mut text = [0; 32];
    // SAFETY: the functions only write to the values they are given, `strftime` with a zero at the end.
    let text = unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut local: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut local);
        libc::strftime(text.as_mut_ptr(), text.len(), c"%z %Y-%m-%d %H:%M:%S".as_ptr(), &local);
        CStr::from_ptr(text.as_ptr())
    };
    text.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_what_happened() {
        let dir = tempfile::tempdir().unwrap();
        assert!(tail(dir.path(), 9).unwrap().is_empty());
        add(dir.path(), "INFO", "started").unwrap();
        add(dir.path(), "ERROR", "failed:\nhttps://a.example/sub?token=abc").unwrap();
        let lines = tail(dir.path(), 9).unwrap();
        assert_eq!((lines[0].level.as_str(), lines[0].message.as_str()), ("INFO", "started"));
        assert_eq!(lines[0].date, crate::traffic::date(0));
        assert_eq!(lines[1].message, "failed: https://a.example/…");

        fs::write(dir.path().join(FILE), "INFO[0000] line\n".repeat(MAX_SIZE as usize / 16 + 1)).unwrap();
        add(dir.path(), "INFO", "after").unwrap();
        assert!(fs::metadata(dir.path().join(FILE)).unwrap().len() < MAX_SIZE * 6 / 10);
        assert_eq!(tail(dir.path(), 1).unwrap()[0].message, "after");
    }
}
