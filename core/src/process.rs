//! The kernel's process.

use crate::api::{Api, app_of, process_name};
use crate::delay::TestEntry;
use crate::log;
use crate::tr;
use anyhow::{Context, Result, bail};
use std::fs::{self, File};
use std::io::Read;
use std::net::{Ipv4Addr, TcpListener};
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
    /// Returns at once; the kernel serves its API once [`Api::is_ready`]. It uses the `proxy`, when there is one, for
    /// the relays of Tailscale.
    pub fn spawn(binary: &Path, config: &Path, dir: &Path, proxy: Option<&str>) -> Result<Self> {
        let mut child = Command::new(binary)
            .envs(proxy.map(|proxy| ("HTTPS_PROXY", proxy)))
            .args(["run", "--disable-color", "-c"])
            .arg(config)
            .arg("-D")
            .arg(dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(log::create(dir)?)
            .spawn()
            .context(tr!("无法启动 sing-box", "Could not start sing-box"))?;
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
        Some(reason.unwrap_or_else(|| tr!("内核已退出：{status}", "The kernel quit: {status}")))
    }

    pub fn id(&self) -> u32 {
        self.child.id()
    }

    pub fn terminate(&self) {
        let _ = self.signal(libc::SIGTERM);
    }

    /// Makes the kernel read its config again. Its connections end.
    pub fn reload(&self) -> Result<()> {
        self.signal(libc::SIGHUP).context(tr!("无法让内核重新加载", "Could not have the kernel reload"))
    }

    fn signal(&self, signal: libc::c_int) -> std::io::Result<()> {
        // Our own child, which has not been waited for: the id cannot be another process's.
        send(self.child.id() as libc::pid_t, signal)
    }
}

fn send(pid: libc::pid_t, signal: libc::c_int) -> std::io::Result<()> {
    // SAFETY: `kill` touches no memory of ours.
    if unsafe { libc::kill(pid, signal) } == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }
}

/// The bytes of memory a process takes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Memory {
    /// What would be free without it.
    Own(u64),
    /// That, and what it shares with other programs, as the system's libraries. The system tells no more of
    /// a process that runs as root.
    WithShared(u64),
}

/// `None` for a process that is gone.
pub fn memory_of(id: u32) -> Result<Option<Memory>> {
    if let Some(bytes) = footprint(id) {
        return Ok(Some(Memory::Own(bytes)));
    }
    let output = Command::new("/bin/ps").args(["-o", "rss=", "-p", &id.to_string()]).output();
    let text =
        String::from_utf8_lossy(&output.context(tr!("无法读取内存", "Could not read the memory in use"))?.stdout)
            .into_owned();
    Ok(text.trim().parse::<u64>().ok().map(|kilobytes| Memory::WithShared(kilobytes * 1024)))
}

fn footprint(id: u32) -> Option<u64> {
    // SAFETY: the system fills in the struct whose version is named, and all zeros are a valid one.
    unsafe {
        let mut usage: libc::rusage_info_v4 = std::mem::zeroed();
        let result = libc::proc_pid_rusage(id as libc::c_int, libc::RUSAGE_INFO_V4, (&raw mut usage).cast());
        (result == 0).then_some(usage.ri_phys_footprint)
    }
}

/// Whether a program has this port, for TCP or UDP. Those of root count too, which `lsof` does not tell a user of, and
/// `netstat` leaves TCP out when an app asks it.
pub fn is_used(port: u16) -> bool {
    [libc::SOCK_STREAM, libc::SOCK_DGRAM].into_iter().any(|kind| is_taken(kind, Ipv4Addr::UNSPECIFIED, port, false))
}

/// Whether a program listens where one for this Mac only would, or at all addresses. The system lets both be, and then
/// gives the first what is for the second. A connection that just ended does not count.
pub fn is_listened(port: u16) -> bool {
    let all = [Ipv4Addr::LOCALHOST, Ipv4Addr::UNSPECIFIED];
    all.into_iter().any(|address| is_taken(libc::SOCK_STREAM, address, port, true))
}

/// Whether a program answers names at all addresses. A user may not ask for a port as low as this at a single one.
pub fn is_name_port_used() -> bool {
    is_taken(libc::SOCK_DGRAM, Ipv4Addr::UNSPECIFIED, 53, true)
}

/// Whether the port cannot be had there. With `shares` others may have it at other addresses.
fn is_taken(kind: libc::c_int, at: Ipv4Addr, port: u16, shares: bool) -> bool {
    // SAFETY: the address and the option are whole ones of the sizes given, and the socket is closed here. It never
    // listens.
    unsafe {
        let socket = libc::socket(libc::AF_INET, kind, 0);
        if socket < 0 {
            return false;
        }
        let shares = libc::c_int::from(shares);
        let size = size_of::<libc::c_int>() as libc::socklen_t;
        libc::setsockopt(socket, libc::SOL_SOCKET, libc::SO_REUSEADDR, (&raw const shares).cast(), size);
        let mut address: libc::sockaddr_in = std::mem::zeroed();
        (address.sin_family, address.sin_port) = (libc::AF_INET as libc::sa_family_t, port.to_be());
        address.sin_addr.s_addr = u32::from(at).to_be();
        let size = size_of::<libc::sockaddr_in>() as libc::socklen_t;
        let is_taken = libc::bind(socket, (&raw const address).cast(), size) != 0
            && std::io::Error::last_os_error().kind() == std::io::ErrorKind::AddrInUse;
        libc::close(socket);
        is_taken
    }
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
            bail!(tr!(
                "无法结束上次残留的内核（进程 {pid}）",
                "Could not end the kernel left over from last time (process {pid})"
            ));
        }
        // One that is gone by now is what is wanted.
        let _ = send(pid, signal);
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
    fn knows_a_port_that_is_used() {
        let port = |own: std::io::Result<std::net::SocketAddr>| own.unwrap().port();
        // For this Mac only, for all, and without a connection.
        for address in ["127.0.0.1:0", "0.0.0.0:0", "[::]:0"] {
            let own = TcpListener::bind(address).unwrap();
            let port = port(own.local_addr());
            assert!(is_used(port) && is_listened(port), "{address}");
        }
        let udp = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        assert!(is_used(port(udp.local_addr())));
        // The other tests take ports too, and may get one that was just let go.
        let is_free_again = |_| {
            let own = TcpListener::bind("127.0.0.1:0").unwrap();
            let free = port(own.local_addr());
            drop(own);
            !is_used(free) && !is_listened(free)
        };
        assert!((0..20).any(is_free_again));
    }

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
        assert!(matches!(memory_of(std::process::id()).unwrap(), Some(Memory::Own(bytes)) if bytes > 1 << 20));
        // One of root's, as the kernel is.
        assert!(matches!(memory_of(1).unwrap(), Some(Memory::WithShared(bytes)) if bytes > 1 << 20));
        // No process has the highest id.
        assert_eq!(memory_of(99_999).unwrap(), None);
    }

    /// Needs the kernel: `SING_BOX=/path/to/sing-box cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn ends_a_leftover_kernel_only() {
        let binary = PathBuf::from(std::env::var("SING_BOX").expect("SING_BOX"));
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("config.json");
        fs::write(&config, r#"{"outbounds":[{"type":"direct"}]}"#).unwrap();
        let mut process = Process::spawn(&binary, &config, dir.path(), None).unwrap();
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
