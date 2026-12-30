//! The other devices that use the kernel, and what the user says of them.

use crate::kernel::{self, lock};
use crate::records;
use core_lib::api::Snapshot;
use core_lib::devices::{self, Device};
use core_lib::tailscale::is_of_tailnet;
use core_lib::traffic::{Visit, date};
use std::collections::HashMap;
use std::net::Ipv4Addr;
use std::path::Path;
use std::sync::{LazyLock, Mutex};
use std::time::SystemTime;

/// What one does now.
#[derive(Debug, Clone, Copy)]
pub struct Use {
    pub connections: usize,
    pub upload_rate: u64,
    pub download_rate: u64,
    /// When it had a connection last.
    pub at: SystemTime,
}

pub struct Seen {
    pub device: Device,
    /// Its address, when it is known now.
    pub ip: Option<Ipv4Addr>,
    /// `None` for one that did not come since the app started.
    pub used: Option<Use>,
    /// What it moved today, and when it was there last.
    pub visit: Visit,
}

/// The days after which a device nobody said anything of is forgotten.
const KEPT_DAYS: u32 = 7;

/// Those that had connections since the app started.
static USED: LazyLock<Mutex<HashMap<Ipv4Addr, Use>>> = LazyLock::new(Mutex::default);

/// Notes who has connections. `own` are the addresses of this Mac.
pub fn note(own: &[Ipv4Addr], snapshot: &Snapshot) {
    let mut now: HashMap<Ipv4Addr, Use> = HashMap::new();
    for connection in &snapshot.connections {
        let ip = connection.source.rsplit_once(':').and_then(|(ip, _)| ip.parse::<Ipv4Addr>().ok());
        let Some(ip) = ip.filter(|ip| ip.is_private() && !own.contains(ip)) else { continue };
        let device =
            now.entry(ip).or_insert(Use { connections: 0, upload_rate: 0, download_rate: 0, at: SystemTime::now() });
        device.connections += 1;
        device.upload_rate += connection.upload_rate;
        device.download_rate += connection.download_rate;
    }
    let mut used = lock(&USED);
    for last in used.values_mut() {
        (last.connections, last.upload_rate, last.download_rate) = (0, 0, 0);
    }
    used.extend(now);
}

/// Those the user said something of, then the others that came.
pub fn list(dir: &Path) -> anyhow::Result<Vec<Seen>> {
    // Those of the Tailscale network have a list of their own.
    let mut saved = devices::list(&kernel::load_template(dir)?);
    saved.retain(|d| !is_of_tailnet(&d.key));
    let used = lock(&USED).clone();
    let visits = records::with(dir, |r| r.traffic.devices(&date(KEPT_DAYS), &date(0)));
    let visits: HashMap<Ipv4Addr, Visit> = visits
        .into_iter()
        .filter(|(ip, _)| !is_of_tailnet(ip))
        .filter_map(|(ip, visit)| Some((ip.parse().ok()?, visit)))
        .collect();
    if saved.is_empty() && used.is_empty() && visits.is_empty() {
        return Ok(vec![]);
    }
    let neighbors = devices::neighbors();
    let key_of = |ip: &Ipv4Addr| neighbors.get(ip).cloned().unwrap_or_else(|| ip.to_string());
    let mut all: Vec<Seen> =
        saved.into_iter().map(|device| Seen { device, ip: None, used: None, visit: Visit::default() }).collect();
    for seen in &mut all {
        let own = |ip: &Ipv4Addr| key_of(ip) == seen.device.key || ip.to_string() == seen.device.key;
        // A device that got another address is there under both; the last one counts.
        let last = used.iter().filter(|(ip, _)| own(ip)).max_by_key(|(_, u)| u.at);
        seen.used = last.map(|(_, u)| *u);
        let known = || neighbors.keys().chain(visits.keys()).find(|ip| own(ip)).copied();
        seen.ip = last.map(|(ip, _)| *ip).or_else(known);
        seen.visit = seen.ip.and_then(|ip| visits.get(&ip).copied()).unwrap_or_default();
    }
    let is_new = |ip: &&Ipv4Addr| all.iter().all(|s| s.ip != Some(**ip) && s.device.key != key_of(ip));
    let mut others: Vec<Ipv4Addr> = used.keys().chain(visits.keys()).filter(is_new).copied().collect();
    others.sort();
    others.dedup();
    let new = |ip: Ipv4Addr| Seen {
        device: Device { key: key_of(&ip), ..Device::default() },
        ip: Some(ip),
        used: used.get(&ip).copied(),
        visit: visits.get(&ip).copied().unwrap_or_default(),
    };
    all.extend(others.into_iter().map(new));
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_lib::api::Connection;

    #[test]
    fn counts_only_other_devices() {
        let from =
            |source: &str, download_rate| Connection { source: source.into(), download_rate, ..Connection::default() };
        let snapshot = Snapshot {
            connections: vec![
                from("192.168.250.9:1", 5),
                from("192.168.250.9:2", 6),
                from("192.168.250.5:3", 1),
                from("198.18.0.1:4", 1),
                from("127.0.0.1:5", 1),
            ],
            ..Snapshot::default()
        };
        let own = [Ipv4Addr::new(192, 168, 250, 5)];
        note(&own, &snapshot);
        let dir = tempfile::tempdir().unwrap();
        let all = list(dir.path()).unwrap();
        let other = all.iter().find(|s| s.ip == Some(Ipv4Addr::new(192, 168, 250, 9))).unwrap();
        assert_eq!((other.used.unwrap().connections, other.used.unwrap().download_rate), (2, 11));
        assert_eq!(all.len(), 1);
        // One that is idle stays, with when it was there last.
        note(&own, &Snapshot::default());
        assert_eq!(list(dir.path()).unwrap()[0].used.unwrap().connections, 0);
        lock(&USED).clear();
    }
}
