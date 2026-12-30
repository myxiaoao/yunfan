//! The other devices of the network.

use super::in_dir;
use crate::{devices, gateway, kernel, rules};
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
    /// Unix milliseconds of its last connection.
    pub last: Option<f64>,
    /// Bytes today.
    pub today_upload: f64,
    /// Bytes today.
    pub today_download: f64,
}

/// What a gateway needs of this Mac, and whether it has that now.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct GatewayState {
    /// What devices take for their router and DNS server, or empty without a network.
    pub address: String,
    /// The subnet mask.
    pub mask: String,
    /// The real router, or empty.
    pub router: String,
    /// Whether the router gave this Mac its address, and may give it another.
    pub leased: bool,
    /// Whether it is on Wi-Fi.
    pub wifi: bool,
    /// Whether the network has IPv6 too, by which devices go around this Mac.
    pub ipv6: bool,
    /// Whether the system passes on what devices send.
    pub forwards: bool,
    /// Whether devices get answers when they ask for names.
    pub answers: bool,
    /// Whether it is kept from sleeping, which only works while it is plugged in.
    pub awake: bool,
    /// Whether it has power.
    pub plugged: bool,
}

/// This Mac as the gateway of other devices.
#[module]
pub struct Gateway;

#[module]
impl Gateway {
    /// Looks at all of it; the answer takes up to some seconds.
    pub async fn state() -> Result<GatewayState, String> {
        let text = |a: Option<std::net::Ipv4Addr>| a.map(|a| a.to_string()).unwrap_or_default();
        let state = super::run(gateway::state).await?;
        Ok(GatewayState {
            address: text(state.address),
            mask: text(state.mask),
            router: text(state.router),
            leased: state.is_leased,
            wifi: state.is_wifi,
            ipv6: state.has_ipv6,
            forwards: state.forwards,
            answers: state.answers,
            awake: state.is_awake,
            plugged: state.is_plugged,
        })
    }

    /// Keeps this Mac awake while it is a gateway and has power, or lets it sleep.
    pub async fn set_keep_awake(on: bool) -> Result<(), String> {
        in_dir(move |dir| {
            crate::settings::change(dir, |s| s.keep_awake = on)?;
            gateway::note_settings(dir);
            gateway::keep_awake(kernel::is_wanted());
            Ok(())
        })
        .await
    }
}

/// The devices that use this Mac's proxy or have it as their gateway.
#[module]
pub struct Devices;

#[module]
impl Devices {
    /// Those the user said something of, then the others that came since the app started.
    pub async fn list() -> Result<Vec<Device>, String> {
        let device = |seen: devices::Seen| {
            let used = seen.used.map(|u| u.at.duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as f64);
            let last = used.or((seen.visit.last > 0).then_some(seen.visit.last as f64 * 1000.0));
            Device {
                key: seen.device.key,
                name: seen.device.name,
                ip: seen.ip.map(|ip| ip.to_string()).unwrap_or_default(),
                target: seen.device.outbound,
                connections: seen.used.map_or(0, |u| u.connections as u32),
                upload: seen.used.map_or(0.0, |u| u.upload_rate as f64),
                download: seen.used.map_or(0.0, |u| u.download_rate as f64),
                last,
                today_upload: seen.visit.moved.0 as f64,
                today_download: seen.visit.moved.1 as f64,
            }
        };
        Ok(in_dir(devices::list).await?.into_iter().map(device).collect())
    }

    /// Keeps a name for one and where it goes. Both empty forgets it.
    pub async fn save(key: String, name: String, target: String) -> Result<(), String> {
        let device = core_lib::devices::Device { key, name, outbound: target, ..Default::default() };
        in_dir(move |dir| rules::change(dir, |t| core_lib::devices::save(t, &device))).await
    }
}
