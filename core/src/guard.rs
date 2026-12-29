//! Goes back to the app before an update, when the new one does not open. The app before makes a copy of itself and
//! starts a process from it, which waits for the new one to say that it is there.

use crate::subscription::write_private;
use crate::tr;
use anyhow::{Context, Result, bail};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

const FOLDER: &str = "app-update";
/// Has the version that is to open. It is there until that has.
const WAITING: &str = "waiting";
/// Tells the app before which version did not open.
const FAILED: &str = "app-update.failed";
/// How long the app before may take to quit.
const QUITS: Duration = Duration::from_secs(600);
const LOOK: Duration = Duration::from_millis(200);

/// Makes a copy of `app` to go back to when `version` does not open, and gives its place.
pub fn keep(dir: &Path, app: &Path, version: &str) -> Result<PathBuf> {
    let folder = dir.join(FOLDER);
    forget(dir);
    fs::create_dir_all(&folder)?;
    let copy = folder.join(app.file_name().context("no name")?);
    copy_app(app, &copy)?;
    write_private(&folder.join(WAITING), version.as_bytes())?;
    Ok(copy)
}

/// The app is open, or the update was not made: there is nothing to go back to.
pub fn forget(dir: &Path) {
    let _ = fs::remove_dir_all(dir.join(FOLDER));
}

/// The version that did not open, told once.
pub fn take_failed(dir: &Path) -> Option<String> {
    let file = dir.join(FAILED);
    let version = fs::read_to_string(&file).ok()?;
    fs::remove_file(&file).ok().map(|()| version)
}

/// Once the process `before` has ended, gives the new app at `app` some `patience`, and then puts `copy` back and
/// calls `open` with it. Whether that was needed.
pub fn watch(
    dir: &Path,
    (app, copy): (&Path, &Path),
    before: i32,
    patience: Duration,
    open: impl FnOnce(&Path) -> Result<()>,
) -> Result<bool> {
    let waiting = dir.join(FOLDER).join(WAITING);
    // SAFETY: the signal 0 only asks whether the process is there.
    let runs = || unsafe { libc::kill(before, 0) } == 0;
    let is_done = |until: Duration, more: &dyn Fn() -> bool| {
        let start = Instant::now();
        while waiting.exists() && more() && start.elapsed() < until {
            std::thread::sleep(LOOK);
        }
        !waiting.exists()
    };
    if is_done(QUITS, &runs) || runs() || is_done(patience, &|| true) {
        return Ok(false);
    }
    let version = fs::read_to_string(&waiting)?;
    end(app);
    let broken = dir.join(FOLDER).join("new.app");
    // One that was only half put in may not be there at all.
    let was_there = fs::rename(app, &broken).is_ok();
    if let Err(error) = copy_app(copy, app) {
        if was_there {
            let _ = fs::remove_dir_all(app);
            let _ = fs::rename(&broken, app);
        }
        return Err(error);
    }
    write_private(&dir.join(FAILED), version.as_bytes())?;
    forget(dir);
    open(app)?;
    Ok(true)
}

/// Shares what is the same with the first as long as nobody changes it, so it takes no room.
fn copy_app(from: &Path, to: &Path) -> Result<()> {
    let copied = Command::new("/bin/cp").arg("-cR").arg(from).arg(to).status()?;
    if copied.success() { Ok(()) } else { bail!(tr!("无法复制云帆", "Could not copy Yunfan")) }
}

/// Ends what runs in an app, which hangs when it gets here.
fn end(app: &Path) {
    let programs = format!("{}/Contents/MacOS/", app.display());
    for signal in ["-TERM", "-KILL"] {
        let found = Command::new("/usr/bin/pkill").args([signal, "-f", &programs]).status();
        if !found.is_ok_and(|status| status.success()) {
            return;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// An app whose program says `says`, and one that has ended.
    fn app(dir: &Path, says: &str) -> (PathBuf, i32) {
        let app = dir.join("A.app");
        let _ = fs::remove_dir_all(&app);
        fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        fs::write(app.join("Contents/MacOS/a"), says).unwrap();
        let mut ended = Command::new("/usr/bin/true").spawn().unwrap();
        ended.wait().unwrap();
        (app, ended.id() as i32)
    }

    #[test]
    fn goes_back_when_the_new_one_does_not_open() {
        let dir = tempfile::tempdir().unwrap();
        let (data, says) = (dir.path().join("data"), |app: &Path| fs::read_to_string(app.join("Contents/MacOS/a")));
        let (old, before) = app(dir.path(), "old");
        let copy = keep(&data, &old, "2").unwrap();
        app(dir.path(), "new");
        let opened = Cell::new(false);
        let open = |app: &Path| {
            opened.set(app == old);
            Ok(())
        };
        assert!(watch(&data, (&old, &copy), before, Duration::from_millis(300), open).unwrap());
        assert_eq!((says(&old).unwrap().as_str(), opened.get()), ("old", true));
        // It is told once, and nothing of it stays.
        assert_eq!((take_failed(&data).as_deref(), take_failed(&data)), (Some("2"), None));
        assert!(!data.join(FOLDER).exists());

        // Also when there is no new one.
        let copy = keep(&data, &old, "3").unwrap();
        fs::remove_dir_all(&old).unwrap();
        assert!(watch(&data, (&old, &copy), before, Duration::ZERO, |_| Ok(())).unwrap());
        assert_eq!(says(&old).unwrap(), "old");
    }

    #[test]
    fn leaves_one_alone_that_opened() {
        let dir = tempfile::tempdir().unwrap();
        let (old, before) = app(dir.path(), "old");
        let copy = keep(dir.path(), &old, "2").unwrap();
        app(dir.path(), "new");
        let data = dir.path().to_owned();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            forget(&data);
        });
        let never = |_: &Path| -> Result<()> { panic!("it opened") };
        assert!(!watch(dir.path(), (&old, &copy), before, Duration::from_secs(20), never).unwrap());
        assert_eq!(fs::read_to_string(old.join("Contents/MacOS/a")).unwrap(), "new");
        assert_eq!(take_failed(dir.path()), None);
    }
}
