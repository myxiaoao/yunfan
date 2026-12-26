//! The app's own log: what it did, and what went wrong. Its lines are as the kernel writes them.

use crate::log::{self, Line, Search};
use crate::tr;
use anyhow::Result;
use std::ffi::CStr;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

pub(crate) const FILE: &str = "app.log";
const MAX_SIZE: u64 = 1 << 20;
/// How the note of each wake begins. A Mac left alone wakes four times an hour, all night.
const WOKE: [&str; 2] = ["睡眠 ", "Slept "];

/// What is noted of a wake.
pub fn woke(seconds: u64) -> String {
    tr!(
        "睡眠 {seconds} 秒后重置了网络，之前的连接已断开",
        "Slept {seconds} s and then reset the network, which closed the old connections"
    )
}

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

/// The last lines that a search finds, oldest first. Without one, wakes that nothing came between are one line.
pub fn search(dir: &Path, search: &Search, limit: usize) -> Result<Vec<Line>> {
    let text = log::end_of(&dir.join(FILE), MAX_SIZE * 2)?;
    if !search.is_empty() {
        return Ok(log::last(text.lines().filter(|l| search.finds(l)), limit));
    }
    let is_wake =
        |line: &str| line.split_once(" INFO ").is_some_and(|(_, what)| WOKE.iter().any(|w| what.starts_with(w)));
    let lines: Vec<&str> = text.lines().collect();
    let runs: Vec<&[&str]> = lines.chunk_by(|a, b| is_wake(a) && is_wake(b)).collect();
    let shown = runs[runs.len().saturating_sub(limit)..].iter().map(|run| {
        let mut line = log::parse(&log::hide(run[run.len() - 1]));
        if run.len() > 1 {
            let first = log::parse(run[0]);
            let part = |text: &str, range: std::ops::Range<usize>| text.get(range).unwrap_or_default().to_owned();
            let since = format!("{} {}", part(&first.date, 5..10), part(&first.time, 0..5));
            line.message += &tr!("（{since} 起共 {} 次）", " ({} times since {since})", run.len());
        }
        line
    });
    Ok(shown.collect())
}

/// The time as the kernel writes it for its connections, in RFC 3339.
pub fn now_utc() -> String {
    let mut text = [0u8; 32];
    // SAFETY: the functions only write to the values they are given, and no more than there is room for.
    let length = unsafe {
        let mut now: libc::time_t = 0;
        libc::time(&mut now);
        let mut time: libc::tm = std::mem::zeroed();
        libc::gmtime_r(&now, &mut time);
        libc::strftime(text.as_mut_ptr().cast(), text.len(), c"%Y-%m-%dT%H:%M:%SZ".as_ptr(), &time)
    };
    String::from_utf8_lossy(&text[..length]).into_owned()
}

/// `+0800 2026-01-02 03:04:05`, here and now.
pub fn now() -> String {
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
        assert!(search(dir.path(), &Search::new(""), 9).unwrap().is_empty());
        add(dir.path(), "INFO", "started").unwrap();
        add(dir.path(), "ERROR", "failed:\nhttps://a.example/sub?token=abc").unwrap();
        let lines = search(dir.path(), &Search::new(""), 9).unwrap();
        assert_eq!((lines[0].level.as_str(), lines[0].message.as_str()), ("INFO", "started"));
        assert_eq!(lines[0].date, crate::traffic::date(0));
        assert_eq!(lines[1].message, "failed: https://a.example/…");
        for time in [600, 900, 61] {
            add(dir.path(), "INFO", &woke(time)).unwrap();
        }
        let lines = search(dir.path(), &Search::new(""), 9).unwrap();
        assert_eq!(lines.len(), 3);
        assert!(lines[2].message.starts_with("睡眠 61 秒后") && lines[2].message.ends_with(" 起共 3 次）"));
        assert_eq!(search(dir.path(), &Search::new("睡眠"), 9).unwrap().len(), 3);

        fs::write(dir.path().join(FILE), "INFO[0000] line\n".repeat(MAX_SIZE as usize / 16 + 1)).unwrap();
        add(dir.path(), "INFO", "after").unwrap();
        assert!(fs::metadata(dir.path().join(FILE)).unwrap().len() < MAX_SIZE * 6 / 10);
        assert_eq!(search(dir.path(), &Search::new(""), 1).unwrap()[0].message, "after");
    }
}
