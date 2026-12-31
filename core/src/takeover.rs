//! What the app changes of the system's network settings while a kernel runs, and gives back after: the proxy
//! and the DNS servers. What there was is in a file until it is given back, so that is made up for later when
//! it fails, or when the app was killed.

use crate::networks;
use crate::subscription::write_private;
use crate::system_dns::{self, Before};
use crate::system_proxy::{self, Taken, Tool, run};
use anyhow::{Result, bail};
use std::fs::{self, File};
use std::io::{Read, Seek, Write};
use std::os::fd::AsRawFd;
use std::path::Path;
use std::thread;
use std::time::Duration;

const PROXY_FILE: &str = "system-proxy";
const DNS_FILE: &str = "system-dns.json";
/// How long the system needs to see a change of its DNS servers, with some to spare: 200 ms were enough.
const MOMENT: Duration = Duration::from_millis(500);
/// Held by the process that changes the settings. In it is the one that took them last: as the app is started
/// again at once, the one before may still be giving them back.
const LOCK_FILE: &str = "system-network.lock";

fn hold(dir: &Path) -> Result<File> {
    let file = File::options().read(true).write(true).create(true).truncate(false).open(dir.join(LOCK_FILE))?;
    // SAFETY: the file is open. The lock ends with it.
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } != 0 {
        bail!(std::io::Error::last_os_error());
    }
    Ok(file)
}

fn own(mut lock: &File) -> Result<()> {
    lock.set_len(0)?;
    lock.rewind()?;
    Ok(lock.write_all(std::process::id().to_string().as_bytes())?)
}

fn is_owned_by(mut lock: &File, process: u32) -> bool {
    let mut text = String::new();
    lock.read_to_string(&mut text).is_ok() && text == process.to_string()
}

/// Leads the system's proxy to this port, but for those hosts.
pub fn take_proxy(dir: &Path, port: u16, bypass: &[String]) -> Result<()> {
    take_proxy_by(&run, dir, port, bypass)
}

/// The same as it was, for the services that are there only since; whether there were any.
pub fn take_new_proxy(dir: &Path) -> Result<bool> {
    let lock = hold(dir)?;
    own(&lock)?;
    let Some(mut taken) = proxy(dir) else { return Ok(false) };
    let keep = |taken: &Taken| write_private(&dir.join(PROXY_FILE), &serde_json::to_vec(taken)?);
    system_proxy::take_new(&run, &mut taken, keep)
}

fn take_proxy_by(run: Tool, dir: &Path, port: u16, bypass: &[String]) -> Result<()> {
    let lock = hold(dir)?;
    own(&lock)?;
    let file = dir.join(PROXY_FILE);
    let keep = |taken: &Taken| write_private(&file, &serde_json::to_vec(taken)?);
    system_proxy::take(run, port, bypass, &mut proxy(dir).unwrap_or_default(), keep)
}

/// Gives the system's proxy back, when it was taken.
pub fn give_back_proxy(dir: &Path) -> Result<()> {
    let _lock = hold(dir)?;
    return_proxy(&run, dir)
}

fn return_proxy(run: Tool, dir: &Path) -> Result<()> {
    let Some(mut taken) = proxy(dir) else { return Ok(()) };
    let result = system_proxy::give_back(run, &mut taken);
    let is_done = result.is_ok() && !system_proxy::is_left(&taken);
    settle(&dir.join(PROXY_FILE), is_done, &serde_json::to_vec(&taken)?)?;
    result
}

/// The same for the DNS servers.
pub fn take_dns(dir: &Path) -> Result<()> {
    let lock = hold(dir)?;
    own(&lock)?;
    let keep = |before: &Before| write_private(&dir.join(DNS_FILE), &serde_json::to_vec(before)?);
    system_dns::take(&run, &mut dns(dir).unwrap_or_default(), keep, false)
}

/// The same for the services that are there only since; whether there were any.
pub fn take_new_dns(dir: &Path) -> Result<bool> {
    let lock = hold(dir)?;
    own(&lock)?;
    let mut before = dns(dir).unwrap_or_default();
    let known = before.len();
    let keep = |before: &Before| write_private(&dir.join(DNS_FILE), &serde_json::to_vec(before)?);
    system_dns::take(&run, &mut before, keep, true)?;
    Ok(before.len() > known)
}

/// Has the system forget the names it looked up while no kernel answered.
pub fn forget_names(dir: &Path) -> Result<()> {
    let Some(device) = networks::interface() else { return Ok(()) };
    let lock = hold(dir)?;
    own(&lock)?;
    let file = dir.join(DNS_FILE);
    let keep = |before: &Before| write_private(&file, &serde_json::to_vec(before)?);
    let mut before = dns(dir).unwrap_or_default();
    let result = system_dns::forget(&run, &device, &mut before, keep, || thread::sleep(MOMENT));
    if file.exists() {
        settle(&file, before.is_empty(), &serde_json::to_vec(&before)?)?;
    }
    result
}

pub fn give_back_dns(dir: &Path) -> Result<()> {
    let _lock = hold(dir)?;
    return_dns(&run, dir)
}

fn return_dns(run: Tool, dir: &Path) -> Result<()> {
    let Some(mut before) = dns(dir) else { return Ok(()) };
    let result = system_dns::give_back(run, &mut before);
    settle(&dir.join(DNS_FILE), result.is_ok() && before.is_empty(), &serde_json::to_vec(&before)?)?;
    result
}

/// Leaves what is still to be given back in the file, or no file.
fn settle(file: &Path, is_done: bool, left: &[u8]) -> Result<()> {
    if is_done { Ok(fs::remove_file(file)?) } else { write_private(file, left) }
}

/// For a process of its own that goes on after the app has quit: gives all back, unless another one took it
/// since.
pub fn give_back_after(dir: &Path, app: u32) -> Result<()> {
    give_back_after_by(&run, dir, app)
}

fn give_back_after_by(run: Tool, dir: &Path, app: u32) -> Result<()> {
    let lock = hold(dir)?;
    if !is_owned_by(&lock, app) {
        return Ok(());
    }
    // One that fails is no reason to leave the other.
    let proxy = return_proxy(run, dir);
    return_dns(run, dir).and(proxy)
}

/// Whether anything is to be given back.
pub fn is_taken(dir: &Path) -> bool {
    dir.join(PROXY_FILE).exists() || dir.join(DNS_FILE).exists()
}

/// The port the system's proxy was led to.
pub fn proxy_port(dir: &Path) -> Option<u16> {
    proxy(dir)?.ports.last().copied()
}

fn proxy(dir: &Path) -> Option<Taken> {
    Taken::read(&fs::read_to_string(dir.join(PROXY_FILE)).ok()?)
}

fn dns(dir: &Path) -> Option<Before> {
    serde_json::from_slice(&fs::read(dir.join(DNS_FILE)).ok()?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

    #[test]
    fn keeps_the_note_until_all_is_given_back() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let fails = AtomicBool::new(false);
        let run = |args: &[&str]| match args[0] {
            "-listallnetworkservices" => Ok("About\nWi-Fi\n".into()),
            _ if fails.load(Relaxed) => bail!("busy"),
            word if word.starts_with("-get") => Ok("Enabled: Yes\nServer: 127.0.0.1\nPort: 7890\n".into()),
            _ => Ok(String::new()),
        };
        take_proxy_by(&run, dir, 7890, &[]).unwrap();
        assert_eq!(proxy_port(dir), Some(7890));
        // Another run of the app has it by now.
        give_back_after_by(&run, dir, 1).unwrap();
        assert!(is_taken(dir));
        fails.store(true, Relaxed);
        assert!(give_back_after_by(&run, dir, std::process::id()).is_err());
        assert_eq!(proxy_port(dir), Some(7890));
        fails.store(false, Relaxed);
        give_back_after_by(&run, dir, std::process::id()).unwrap();
        assert!(!is_taken(dir));
    }
}
