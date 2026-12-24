//! The kernel's log file.

use anyhow::Result;
use fancy_regex::Regex;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

const FILE: &str = "kernel.log";
/// Files of earlier runs that are kept: what went wrong is often followed by a few restarts.
const KEPT: usize = 5;
/// The kernel logs every connection, so the file is kept from growing without end.
const MAX_SIZE: u64 = 5 << 20;
const TAIL_SIZE: u64 = 256 << 10;

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// `HH:MM:SS`, empty when the line has none.
    pub time: String,
    pub level: String,
    pub message: String,
}

pub fn path(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

/// The file of an earlier run, 1 for the one before this.
fn earlier(dir: &Path, age: usize) -> PathBuf {
    dir.join(format!("kernel.{age}.log"))
}

/// Makes room for one more earlier file.
fn shift(dir: &Path) -> Result<()> {
    for age in (1..KEPT).rev().filter(|a| earlier(dir, *a).exists()) {
        fs::rename(earlier(dir, age), earlier(dir, age + 1))?;
    }
    Ok(())
}

/// Starts a new file and keeps those before, which tell why earlier runs ended.
pub fn create(dir: &Path) -> Result<File> {
    if path(dir).exists() {
        shift(dir)?;
        fs::rename(path(dir), earlier(dir, 1))?;
    }
    // Appending lets `trim` empty the file while the kernel writes to it.
    Ok(OpenOptions::new().create(true).append(true).open(path(dir))?)
}

pub fn trim(dir: &Path) -> Result<()> {
    if fs::metadata(path(dir))?.len() > MAX_SIZE {
        shift(dir)?;
        fs::copy(path(dir), earlier(dir, 1))?;
        OpenOptions::new().write(true).open(path(dir))?.set_len(0)?;
    }
    Ok(())
}

/// The last lines, oldest first.
pub fn tail(dir: &Path, limit: usize) -> Result<Vec<Line>> {
    if !path(dir).exists() {
        return Ok(vec![]);
    }
    let mut file = File::open(path(dir))?;
    let start = file.metadata()?.len().saturating_sub(TAIL_SIZE);
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = vec![];
    file.read_to_end(&mut bytes)?;
    let text = String::from_utf8_lossy(&bytes);
    // Reading from the middle of the file starts in the middle of a line.
    let lines: Vec<&str> = text.lines().skip(usize::from(start > 0)).filter(|l| !l.is_empty()).collect();
    Ok(lines[lines.len().saturating_sub(limit)..].iter().map(|l| parse(l)).collect())
}

/// `+0800 2026-01-02 03:04:05 INFO [123 4ms] message`, or `FATAL[0000] message` before the kernel
/// has read its config.
pub fn parse(line: &str) -> Line {
    static PATTERN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:\S+ \S+ (\d\d:\d\d:\d\d) )?([A-Z]{4,5})(?:\[\d+\])? (?:\[\d+ [^\]]*\] )?(.*)$").expect("valid pattern")
    });
    let Ok(Some(found)) = PATTERN.captures(line) else {
        return Line { time: String::new(), level: String::new(), message: line.to_owned() };
    };
    let part = |i| found.get(i).map_or(String::new(), |m| m.as_str().to_owned());
    Line { time: part(1), level: part(2), message: part(3) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn parses_both_formats() {
        let line = parse("+0800 2026-01-02 03:04:05 INFO [123 4.5s] router: match");
        assert_eq!((line.time.as_str(), line.level.as_str(), line.message.as_str()), ("03:04:05", "INFO", "router: match"));
        let line = parse("FATAL[0000] start service: port in use");
        assert_eq!((line.level.as_str(), line.message.as_str()), ("FATAL", "start service: port in use"));
        assert_eq!(parse("goroutine 1 [running]:").message, "goroutine 1 [running]:");
    }

    #[test]
    fn keeps_the_last_runs_and_a_bounded_file() {
        let dir = tempfile::tempdir().unwrap();
        writeln!(create(dir.path()).unwrap(), "INFO[0000] first run").unwrap();
        let mut file = create(dir.path()).unwrap();
        assert!(fs::read_to_string(earlier(dir.path(), 1)).unwrap().contains("first run"));

        for i in 0..5 {
            writeln!(file, "INFO[0000] line {i}").unwrap();
        }
        let last: Vec<_> = tail(dir.path(), 2).unwrap().into_iter().map(|l| l.message).collect();
        assert_eq!(last, ["line 3", "line 4"]);

        file.write_all(&vec![b'x'; MAX_SIZE as usize]).unwrap();
        trim(dir.path()).unwrap();
        writeln!(file, "INFO[0000] after").unwrap();
        assert_eq!(fs::read_to_string(path(dir.path())).unwrap(), "INFO[0000] after\n");
        assert!(fs::read_to_string(earlier(dir.path(), 2)).unwrap().contains("first run"));
        for _ in 0..KEPT {
            create(dir.path()).unwrap();
        }
        assert!(earlier(dir.path(), KEPT).exists() && !earlier(dir.path(), KEPT + 1).exists());
    }
}
