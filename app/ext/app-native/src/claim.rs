//! Leaves the folder to the app that already runs.

use core_lib::claim::{Claim, claim};
use std::fs::File;
use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;
use std::time::Duration;

/// How long one that is quitting may take.
const PATIENCE: Duration = Duration::from_secs(3);

/// Kept until the app ends.
static OWN: OnceLock<File> = OnceLock::new();

/// Whether this is the only app that runs. The window of the other one opens in its place.
pub fn is_only(dir: &Path) -> anyhow::Result<bool> {
    if OWN.get().is_some() {
        return Ok(true);
    }
    match claim(dir, &std::env::current_exe()?, PATIENCE)? {
        Claim::Own(file) => {
            let _ = OWN.set(file);
            Ok(true)
        }
        Claim::Of(program) => {
            if let Some(app) = program.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")) {
                // Once this one is gone, or macOS may take it for the one that is meant.
                let show = Command::new("/bin/sh").args(["-c", "sleep 1; exec /usr/bin/open \"$0\""]).arg(app).spawn();
                // Without it the other one still runs, only out of sight.
                drop(show);
            }
            Ok(false)
        }
    }
}
