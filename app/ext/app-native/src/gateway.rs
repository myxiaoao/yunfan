//! What a gateway for other devices needs of this Mac, and whether it has that now.

use crate::kernel::{self, lock};
use crate::settings;
use core_lib::lan::{self, Share};
use core_lib::networks;
use std::net::{Ipv4Addr, UdpSocket};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Keeps this Mac awake while it runs.
static AWAKE: Mutex<Option<Child>> = Mutex::new(None);
const DNS_TIMEOUT: Duration = Duration::from_secs(2);

pub struct State {
    /// What devices have to be told.
    pub address: Option<Ipv4Addr>,
    pub mask: Option<Ipv4Addr>,
    pub router: Option<Ipv4Addr>,
    /// Whether the router gave this Mac its address, and may give it another.
    pub is_leased: bool,
    pub is_wifi: bool,
    /// Whether devices can have an address for IPv6 too, which goes around this Mac.
    pub has_ipv6: bool,
    pub forwards: bool,
    /// Whether names asked for at the address get an answer.
    pub answers: bool,
    /// Whether it is kept from sleeping, and whether it has the power for that.
    pub is_awake: bool,
    pub is_plugged: bool,
}

/// Whether the settings ask for that, as last read.
static WANTED: AtomicBool = AtomicBool::new(false);

/// Reads the settings again.
pub fn note_settings(dir: &Path) {
    let is_wanted = settings::load(dir).is_ok_and(|s| {
        let is_gateway = s.tun && s.share == Share::Gateway && s.keep_awake;
        // Who opened a port wants to get here from afar, where nobody can wake this Mac.
        is_gateway || (s.tailscale && !s.tailscale_ports.is_empty() && s.tailscale_awake)
    });
    WANTED.store(is_wanted, Ordering::Relaxed);
}

/// Keeps this Mac from sleeping while the kernel `runs` and devices may need it, or lets it sleep again. Only
/// with the power connected: on its battery it would soon be empty.
pub fn keep_awake(runs: bool) {
    let is_wanted = runs && WANTED.load(Ordering::Relaxed);
    let mut awake = lock(&AWAKE);
    let is_there = awake.as_mut().is_some_and(|c| c.try_wait().is_ok_and(|end| end.is_none()));
    if is_wanted && !is_there {
        // It ends with the app, however that ends.
        let app = std::process::id().to_string();
        let mut tool = Command::new("/usr/bin/caffeinate");
        *awake = tool.args(["-s", "-w", &app]).stdin(Stdio::null()).spawn().ok();
    } else if !is_wanted && let Some(mut child) = awake.take() {
        let _ = child.kill();
        let _ = child.wait();
    }
}

pub fn state() -> State {
    let way = networks::way_out();
    let interface = way.as_ref().map(|(_, i)| i.as_str()).unwrap_or_default();
    let said = said(&["/sbin/ifconfig", interface]);
    let (address, mask) = own(&said).unzip();
    let ports = self::said(&["/usr/sbin/networksetup", "-listallhardwareports"]);
    State {
        address,
        mask,
        router: way.as_ref().map(|(router, _)| *router),
        is_leased: !self::said(&["/usr/sbin/ipconfig", "getpacket", interface]).trim().is_empty(),
        is_wifi: is_wifi(&ports, interface),
        has_ipv6: lan::has_ipv6(&said),
        forwards: lan::is_forwarding(),
        answers: address.is_some_and(answers),
        is_awake: lock(&AWAKE).is_some(),
        is_plugged: self::said(&["/usr/bin/pmset", "-g", "ps"]).contains("AC Power"),
    }
}

fn said(command: &[&str]) -> String {
    let output = Command::new(command[0]).args(&command[1..]).output();
    output.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}

/// From a line as `inet 192.168.1.5 netmask 0xffffff00 broadcast 192.168.1.255`.
fn own(text: &str) -> Option<(Ipv4Addr, Ipv4Addr)> {
    let line = text.lines().find_map(|l| l.trim().strip_prefix("inet "))?;
    let mut words = line.split(' ');
    let address = words.next()?.parse().ok()?;
    let mask = words.nth(1)?.strip_prefix("0x")?;
    Some((address, u32::from_str_radix(mask, 16).ok()?.into()))
}

fn is_wifi(ports: &str, interface: &str) -> bool {
    let mut lines = ports.lines();
    lines.any(|l| l == "Hardware Port: Wi-Fi") && lines.next() == Some(&format!("Device: {interface}"))
}

/// Asks for a name as a device does.
fn answers(address: Ipv4Addr) -> bool {
    const QUESTION: &[u8] = b"\x12\x34\x01\x00\x00\x01\x00\x00\x00\x00\x00\x00\x07example\x03com\x00\x00\x01\x00\x01";
    let ask = || -> std::io::Result<bool> {
        let socket = UdpSocket::bind((address, 0))?;
        socket.set_read_timeout(Some(DNS_TIMEOUT))?;
        socket.send_to(QUESTION, (address, 53))?;
        let mut answer = [0; 512];
        let length = socket.recv(&mut answer)?;
        // The same number, and one answer at least.
        Ok(length > 12 && answer[..2] == QUESTION[..2] && answer[6..8] != [0, 0])
    };
    kernel::is_wanted() && ask().unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_the_system_says() {
        let text = "en0: flags=8863<UP> mtu 1500\n\tinet6 fe80::1%en0 prefixlen 64\n\tinet 192.168.1.5 netmask 0xffffff00 broadcast 192.168.1.255\n";
        assert_eq!(own(text), Some((Ipv4Addr::new(192, 168, 1, 5), Ipv4Addr::new(255, 255, 255, 0))));
        let ports =
            "\nHardware Port: Ethernet\nDevice: en5\n\nHardware Port: Wi-Fi\nDevice: en0\nEthernet Address: x\n";
        assert_eq!((is_wifi(ports, "en0"), is_wifi(ports, "en5")), (true, false));
    }
}
