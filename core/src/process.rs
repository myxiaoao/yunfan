//! The kernel's process.

use crate::api::{Api, app_of, process_name};
use crate::delay::TestEntry;
use crate::log;
use anyhow::{Context, Result, bail};
use std::fs::{self, File};
use std::io::Read;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const STOP_TIMEOUT: Duration = Duration::from_secs(3);
const PID_FILE: &str = "kernel.pid";

/// Stops the kernel when dropped.
pub struct Process {
    child: Child,
    dir: PathBuf,
}

impl Process {
    /// Returns at once; the kernel serves its API once [`Api::is_ready`].
    pub fn spawn(binary: &Path, config: &Path, dir: &Path) -> Result<Self> {
        let mut child = Command::new(binary)
            .args(["run", "--disable-color", "-c"])
            .arg(config)
            .arg("-D")
            .arg(dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(log::create(dir)?)
            .spawn()
            .context("无法启动 sing-box")?;
        if let Err(e) = fs::write(dir.join(PID_FILE), child.id().to_string()) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(e.into());
        }
        Ok(Self { child, dir: dir.to_owned() })
    }

    /// Why the kernel ended, or `None` while it runs.
    pub fn exited(&mut self) -> Option<String> {
        let status = self.child.try_wait().ok()??;
        let last = log::tail(&self.dir, 1).unwrap_or_default().pop();
        // Only a fatal line is about the end: others say what the kernel did before it.
        let reason = last.filter(|l| l.level == "FATAL").map(|l| l.message);
        Some(reason.unwrap_or_else(|| format!("内核已退出：{status}")))
    }

    pub fn id(&self) -> u32 {
        self.child.id()
    }

    pub fn terminate(&self) {
        self.signal(libc::SIGTERM);
    }

    /// Makes the kernel read its config again. Its connections end.
    pub fn reload(&self) {
        self.signal(libc::SIGHUP);
    }

    fn signal(&self, signal: libc::c_int) {
        // Our own child, which has not been waited for: the id cannot be another process's.
        send(self.child.id() as libc::pid_t, signal);
    }
}

fn send(pid: libc::pid_t, signal: libc::c_int) {
    // SAFETY: `kill` touches no memory of ours.
    unsafe { libc::kill(pid, signal) };
}

/// How many bytes of memory each of these processes takes, `None` for one that is gone. The system tells
/// us nothing of a kernel that runs as root, but it does tell `ps`.
pub fn memory_of(ids: &[u32]) -> Result<Vec<Option<u64>>> {
    let list = ids.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
    let output = Command::new("/bin/ps").args(["-o", "pid=,rss=", "-p", &list]).output().context("无法读取内存")?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let found = |id: &u32| {
        let own = text.lines().filter_map(|l| l.trim().split_once(' ')).find(|(pid, _)| *pid == id.to_string())?;
        Some(own.1.trim().parse::<u64>().ok()? * 1024)
    };
    Ok(ids.iter().map(found).collect())
}

/// The program that listens at a port, as an app or a file. `None` also when it is another user's, of
/// which the system does not tell.
pub fn holder_of(port: u16) -> Option<String> {
    let output =
        Command::new("/usr/sbin/lsof").args(["-nP", "-sTCP:LISTEN", "-Fp", &format!("-iTCP:{port}")]).output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let pid = text.lines().find_map(|l| l.strip_prefix('p'))?;
    let output = Command::new("/bin/ps").args(["-o", "comm=", "-p", pid]).output().ok()?;
    let path = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    Some(app_of(&path).unwrap_or(process_name(&path)).to_owned()).filter(|name| !name.is_empty())
}

/// Ends the kernel of an earlier run that was killed before it could stop it.
pub fn stop_leftover(binary: &Path, dir: &Path) -> Result<()> {
    let file = dir.join(PID_FILE);
    let Some(pid) = fs::read_to_string(&file).ok().and_then(|t| t.trim().parse::<libc::pid_t>().ok()) else {
        return Ok(());
    };
    // The system may have given the id to another program since.
    let is_kernel = || {
        let output = Command::new("/bin/ps").args(["-o", "comm=", "-p", &pid.to_string()]).output();
        output.is_ok_and(|o| Path::new(String::from_utf8_lossy(&o.stdout).trim()) == binary)
    };
    let start = Instant::now();
    let mut signal = libc::SIGTERM;
    while is_kernel() {
        if start.elapsed() > STOP_TIMEOUT * 2 {
            bail!("无法结束上次残留的内核（进程 {pid}）");
        }
        send(pid, signal);
        std::thread::sleep(Duration::from_millis(100));
        if start.elapsed() > STOP_TIMEOUT {
            signal = libc::SIGKILL;
        }
    }
    fs::remove_file(&file)?;
    Ok(())
}

impl Drop for Process {
    fn drop(&mut self) {
        let _ = fs::remove_file(self.dir.join(PID_FILE));
        if self.exited().is_some() {
            return;
        }
        self.terminate();
        let deadline = Instant::now() + STOP_TIMEOUT;
        while self.exited().is_none() {
            if Instant::now() > deadline {
                let _ = self.child.kill();
                let _ = self.child.wait();
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

/// Addresses of this run's own for the API and the delay tests: free ports and random secrets.
pub fn new_addresses() -> Result<(Api, TestEntry)> {
    // Both are held until both are known, so they differ.
    let api = TcpListener::bind("127.0.0.1:0")?;
    let test = TcpListener::bind("127.0.0.1:0")?;
    Ok((
        Api { port: api.local_addr()?.port(), secret: secret()? },
        TestEntry { port: test.local_addr()?.port(), password: secret()? },
    ))
}

fn secret() -> Result<String> {
    let mut bytes = [0u8; 16];
    File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_who_holds_a_port() {
        let own = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = own.local_addr().unwrap().port();
        let name = std::env::current_exe().unwrap().file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!(holder_of(port), Some(name));
        drop(own);
        assert_eq!(holder_of(port), None);
    }

    #[test]
    fn reads_the_memory_of_processes() {
        // No process has the highest id.
        let found = memory_of(&[std::process::id(), 99_999, 1]).unwrap();
        assert!(found[0].unwrap() > 1 << 20 && found[1].is_none());
        // One of root's, as the kernel is.
        assert!(found[2].unwrap() > 1 << 20);
    }

    /// Needs the kernel: `SING_BOX=/path/to/sing-box cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn ends_a_leftover_kernel_only() {
        let binary = PathBuf::from(std::env::var("SING_BOX").expect("SING_BOX"));
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("config.json");
        fs::write(&config, r#"{"outbounds":[{"type":"direct"}]}"#).unwrap();
        let mut process = Process::spawn(&binary, &config, dir.path()).unwrap();
        std::thread::sleep(Duration::from_millis(500));

        stop_leftover(Path::new("/another/program"), dir.path()).unwrap();
        assert!(process.exited().is_none());
        fs::write(dir.path().join(PID_FILE), process.child.id().to_string()).unwrap();
        // The child stays a zombie until it is waited for, and a zombie has no path.
        stop_leftover(&binary, dir.path()).unwrap();
        assert!(process.exited().is_some());
        stop_leftover(&binary, dir.path()).unwrap();
    }
}
