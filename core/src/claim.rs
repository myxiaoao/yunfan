//! One app at a time: a second one would end the kernel of the first and take its socket.

use anyhow::Result;
use std::fs::{self, File, TryLockError};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const LOCK_FILE: &str = "app.lock";

pub enum Claim {
    /// The folder is this app's while the file is open. The system closes it with the process, however that ends.
    Own(File),
    /// The program of the app that has it.
    Of(PathBuf),
}

/// Takes the folder for `program`. One that is just quitting, as before a restart, is waited for.
pub fn claim(dir: &Path, program: &Path, patience: Duration) -> Result<Claim> {
    fs::create_dir_all(dir)?;
    let path = dir.join(LOCK_FILE);
    let mut file = File::options().read(true).write(true).create(true).truncate(false).open(&path)?;
    let start = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => break,
            Err(TryLockError::Error(e)) => return Err(e.into()),
            Err(TryLockError::WouldBlock) if start.elapsed() < patience => {
                std::thread::sleep(Duration::from_millis(50))
            }
            Err(TryLockError::WouldBlock) => {
                return Ok(Claim::Of(fs::read_to_string(&path).unwrap_or_default().into()));
            }
        }
    }
    file.set_len(0)?;
    file.write_all(program.to_string_lossy().as_bytes())?;
    Ok(Claim::Own(file))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lets_one_app_have_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        let ask =
            |program: &str, patience| claim(dir.path(), Path::new(program), Duration::from_millis(patience)).unwrap();
        let Claim::Own(first) = ask("/Applications/A.app/a", 0) else { panic!("nobody has it") };
        assert!(matches!(ask("/b", 100), Claim::Of(program) if program == Path::new("/Applications/A.app/a")));

        // One that quits meanwhile makes room.
        let quits = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            drop(first);
        });
        let Claim::Own(second) = ask("/b", 5000) else { panic!("the first has quit") };
        quits.join().unwrap();
        assert!(matches!(ask("/c", 0), Claim::Of(program) if program == Path::new("/b")));
        drop(second);
    }
}
