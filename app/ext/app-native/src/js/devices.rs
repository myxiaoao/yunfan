//! The other devices of the network.

use super::in_dir;
use crate::{devices, rules};
use nsh_core::prelude::*;
use std::time::UNIX_EPOCH;

/// Another device that uses the kernel.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Device {
    /// What it is known by: its hardware address, or its IP when that one is not known.
    pub key: String,
    /// What the user calls it, or empty.
    pub name: String,
    /// Its IP, or empty when it is not there.
    pub ip: String,
    /// Where all of it goes: a group, a node, `DIRECT` or `REJECT`. Empty for the rules.
    pub target: String,
    /// How many connections it has now.
    pub connections: u32,
    /// Bytes a second.
    pub upload: f64,
    /// Bytes a second.
    pub download: f64,
    /// Unix milliseconds of its last connection since the app started.
    pub last: Option<f64>,
}

/// The devices that use this Mac's proxy or have it as their gateway.
#[module]
pub struct Devices;

#[module]
impl Devices {
    /// Those the user said something of, then the others that came since the app started.
    pub async fn list() -> Result<Vec<Device>, String> {
        let device = |seen: devices::Seen| {
            let last = seen.used.map(|u| u.at.duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as f64);
            Device {
                key: seen.device.key,
                name: seen.device.name,
                ip: seen.ip.map(|ip| ip.to_string()).unwrap_or_default(),
                target: seen.device.outbound,
                connections: seen.used.map_or(0, |u| u.connections as u32),
                upload: seen.used.map_or(0.0, |u| u.upload_rate as f64),
                download: seen.used.map_or(0.0, |u| u.download_rate as f64),
                last,
            }
        };
        Ok(in_dir(devices::list).await?.into_iter().map(device).collect())
    }

    /// Keeps a name for one and where it goes. Both empty forgets it.
    pub async fn save(key: String, name: String, target: String) -> Result<(), String> {
        let device = core_lib::devices::Device { key, name, outbound: target };
        in_dir(move |dir| rules::change(dir, |t| core_lib::devices::save(t, &device))).await
    }
}
