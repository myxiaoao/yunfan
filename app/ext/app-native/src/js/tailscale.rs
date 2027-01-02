//! The Tailscale network.

use super::in_dir;
use crate::kernel;
use crate::settings;
use crate::taildrop;
use crate::tailscale::{self, Own, State};
use core_lib::process;
use core_lib::tailscale::{Details, Link, Listed};
use nsh_core::prelude::*;
use std::path::Path;

/// How this Mac stands with the network.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct TailscaleState {
    /// `off`, `stopped` without a kernel, `locked` when the kernel cannot open its keys any more, `login`,
    /// `approval` while the administrator of the network has to agree, `connecting` or `on`.
    pub state: String,
    /// The page to log in at, or empty as long as there is none.
    pub login: String,
    /// The name of the network, when it is known.
    pub network: String,
    /// What tells the network that the ports, networks and exit of the settings are for. It is another a moment after
    /// this Mac came to one, and the settings with it.
    pub entered: String,
}

/// A port of this Mac that a device of the network wanted, and was refused.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct AskedPort {
    /// The port.
    pub port: u32,
    /// Whether that was over UDP.
    pub udp: bool,
    /// The name of the device, or its address.
    pub device: String,
    /// The address it came from.
    pub from: String,
    /// When it last did, in milliseconds since 1970.
    pub at: f64,
}

/// A file that a device of the network sent to this Mac.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct ReceivedFile {
    /// Its name, as the device has it.
    pub name: String,
    /// The name of the device; empty when it is not known any more.
    pub from: String,
    /// Why it is not in the Downloads folder, or empty.
    pub problem: String,
}

/// A device of the network.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct TailnetDevice {
    /// Its name with that of the network, which other programs know it by.
    pub name: String,
    /// The name without that.
    pub title: String,
    /// What it calls itself.
    pub host: String,
    /// Whether it is this Mac.
    pub own: bool,
    /// Whether it is in the network now.
    pub online: bool,
    /// Whether something was sent or received lately.
    pub active: bool,
    /// Its addresses in the network.
    pub addresses: Vec<String>,
    /// Its system, as `macOS` or `linux`.
    pub os: String,
    /// Whose it is.
    pub user: String,
    /// Whether somebody else shares it with the user.
    pub shared: bool,
    /// Whether others may go to the internet through it.
    pub exit: bool,
    /// Bytes since the kernel started.
    pub received: f64,
    /// Bytes since the kernel started.
    pub sent: f64,
    /// Bytes it sent through this Mac today.
    pub today_sent: f64,
    /// Bytes it received through this Mac today.
    pub today_received: f64,
    /// Where all it sends to the internet through this Mac goes: a group, a node, `DIRECT` or `REJECT`. Empty for
    /// the rules.
    pub target: String,
    /// Whether its login has ended.
    pub expired: bool,
    /// When that ends, as RFC 3339 has it, or empty.
    pub expires: String,
    /// When it was online last, or empty.
    pub seen: String,
    /// How it was reached while it was connected to this Mac; `null` when it was not since the app opened.
    pub last: Option<LastLink>,
}

/// How a device was reached when it was connected to this Mac the last time.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct LastLink {
    /// The way there.
    pub link: TailnetLink,
    /// When that was, in milliseconds since 1970.
    pub at: f64,
}

/// How this Mac reaches a device.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct TailnetLink {
    /// Whether nothing is between them.
    pub direct: bool,
    /// The address it answers at, or the name of the relay.
    pub via: String,
    /// Milliseconds until its answer.
    pub delay: f64,
}

/// With what this Mac has of each by itself.
fn known(dir: &Path, all: Vec<(Listed, Details)>) -> anyhow::Result<Vec<TailnetDevice>> {
    // Without details there still is the address it is listed with.
    let addresses = |(listed, details): &(Listed, Details)| match &details.addresses[..] {
        [] => vec![listed.address.clone()],
        all => all.to_vec(),
    };
    let addresses: Vec<Vec<String>> = all.iter().map(addresses).collect();
    let own = tailscale::own_of(dir, &addresses.iter().map(Vec::as_slice).collect::<Vec<_>>())?;
    let all = all.into_iter().zip(addresses).zip(own);
    Ok(all.map(|(((listed, details), addresses), own)| device(listed, details, addresses, own)).collect())
}

fn link(l: Link) -> TailnetLink {
    TailnetLink { direct: l.is_direct, via: l.via, delay: l.delay.as_secs_f64() * 1000.0 }
}

fn device(listed: Listed, details: Details, addresses: Vec<String>, own: Own) -> TailnetDevice {
    TailnetDevice {
        title: core_lib::tailscale::title(&listed.name).to_owned(),
        last: tailscale::last_link(&listed.name).map(|(l, at)| LastLink { link: link(l), at: at as f64 * 1000.0 }),
        name: listed.name,
        host: details.host,
        own: listed.is_own,
        online: listed.is_online,
        active: details.is_active,
        addresses,
        os: details.os,
        user: details.user,
        shared: details.is_shared,
        exit: details.is_exit,
        received: details.received as f64,
        sent: details.sent as f64,
        today_sent: own.moved.0 as f64,
        today_received: own.moved.1 as f64,
        target: own.way,
        expired: details.is_expired,
        expires: details.expires,
        seen: details.seen,
    }
}

/// The network of the user's devices, which the kernel is in by itself.
#[module]
pub struct Tailscale;

#[module]
impl Tailscale {
    /// How it stands. It asks the kernel, which takes a moment.
    pub async fn state() -> Result<TailscaleState, String> {
        let (state, entered) = in_dir(|dir| Ok((tailscale::state(dir)?, tailscale::entered(dir)?))).await?;
        let known = if let State::Known(known) = &state { known.clone() } else { Default::default() };
        let state = match state {
            State::Off => "off",
            State::Stopped => "stopped",
            State::Locked => "locked",
            State::Known(known) => match known.state.as_str() {
                "Running" => "on",
                "NeedsLogin" => "login",
                "NeedsMachineAuth" => "approval",
                _ => "connecting",
            },
        };
        Ok(TailscaleState { state: state.into(), login: known.login, network: known.network, entered })
    }

    /// Joins the network, or leaves it for now: this Mac stays logged in. It ends all connections.
    pub async fn set_on(on: bool) -> Result<(), String> {
        in_dir(move |dir| tailscale::set_on(dir, on)).await
    }

    /// Uses the networks its devices share, or not.
    pub async fn set_routes(on: bool) -> Result<(), String> {
        in_dir(move |dir| settings::put_to_use(dir, |s| s.tailscale_routes = on)).await
    }

    /// Its devices, this Mac first and then those that are online.
    pub async fn devices() -> Result<Vec<TailnetDevice>, String> {
        in_dir(|dir| known(dir, tailscale::devices(dir)?)).await
    }

    /// One by its name, as it is now; `null` when it is gone.
    pub async fn device(name: String) -> Result<Option<TailnetDevice>, String> {
        in_dir(move |dir| Ok(known(dir, tailscale::device(dir, &name)?.into_iter().collect())?.pop())).await
    }

    /// This Mac as the network has it now: when its login ends, and whether others may use it as an exit.
    pub async fn own() -> Result<Option<TailnetDevice>, String> {
        in_dir(|dir| Ok(known(dir, tailscale::own(dir)?.into_iter().collect())?.pop())).await
    }

    /// Asks one for an answer, for up to five seconds; `null` without one.
    pub async fn ping(name: String) -> Result<Option<TailnetLink>, String> {
        Ok(in_dir(move |dir| tailscale::ping(dir, &name)).await?.map(link))
    }

    /// The ports of this Mac that its devices wanted and that wait for the user, the last first.
    pub async fn asked() -> Result<Vec<AskedPort>, String> {
        let asked = in_dir(tailscale::asked).await?;
        let port = |a: tailscale::Asked| AskedPort {
            port: a.port.into(),
            udp: a.is_udp,
            device: a.name.unwrap_or_else(|| a.from.clone()),
            from: a.from,
            at: a.at as f64 * 1000.0,
        };
        Ok(asked.into_iter().map(port).collect())
    }

    /// The names of the devices that came to the network since the last time this was asked.
    pub async fn arrived() -> Result<Vec<String>, String> {
        let title = |d: &Listed| core_lib::tailscale::title(&d.name).to_owned();
        in_dir(move |_| Ok(tailscale::arrived().iter().map(title).collect())).await
    }

    /// The files that came since the last time this was asked. They are in the Downloads folder by then.
    pub async fn received() -> Result<Vec<ReceivedFile>, String> {
        let file = |a: taildrop::Arrival| ReceivedFile {
            name: a.file.name,
            from: a.file.from,
            problem: a.saved.err().map(|e| format!("{e:#}")).unwrap_or_default(),
        };
        in_dir(move |_| Ok(taildrop::arrived().into_iter().map(file).collect())).await
    }

    /// Shows the last of them in the Finder, or the folder.
    pub async fn show_files() -> Result<(), String> {
        in_dir(|_| taildrop::show()).await
    }

    /// Sends all that a device has go to the internet through this Mac to a group or a node, or by the rules when it
    /// is empty.
    pub async fn set_target(name: String, target: String) -> Result<(), String> {
        in_dir(move |dir| tailscale::set_way(dir, &name, &target)).await
    }

    /// Those of these ports that a program of this Mac listens at, but for the app itself.
    pub async fn used_ports(ports: Vec<u32>) -> Result<Vec<u32>, String> {
        in_dir(move |dir| {
            let own = core_lib::tailscale::own_ports(&kernel::load_template(dir)?);
            let is_used =
                |port: &u32| u16::try_from(*port).is_ok_and(|port| !own.contains(&port) && process::is_used(port));
            Ok(ports.into_iter().filter(is_used).collect())
        })
        .await
    }

    /// Keeps this Mac awake while its devices may need it and it has power, or lets it sleep.
    pub async fn set_awake(on: bool) -> Result<(), String> {
        in_dir(move |dir| tailscale::set_awake(dir, on)).await
    }

    /// Opens a port to the device at an address, beside those that may connect to it already.
    pub async fn allow_port(port: u32, from: String) -> Result<(), String> {
        in_dir(move |dir| tailscale::allow(dir, port.try_into()?, &from)).await
    }

    /// Opens a port to the devices with these addresses only, or to all with `null`.
    pub async fn set_port_devices(port: u32, addresses: Option<Vec<String>>) -> Result<(), String> {
        in_dir(move |dir| tailscale::set_guests(dir, port.try_into()?, addresses.as_deref())).await
    }

    /// The private networks this Mac is in, as `192.168.1.0/24`.
    pub async fn networks() -> Result<Vec<String>, String> {
        in_dir(|_| Ok(core_lib::lan::networks())).await
    }

    /// Lets its devices reach these networks through this Mac: none for an empty text.
    pub async fn set_networks(text: String) -> Result<(), String> {
        in_dir(move |dir| tailscale::set_networks(dir, &text)).await
    }

    /// Lets its devices go to the internet through this Mac, by the rules here, or not.
    pub async fn set_exit(on: bool) -> Result<(), String> {
        in_dir(move |dir| settings::put_to_use(dir, |s| s.tailscale_exit = on)).await
    }

    /// Says nothing of a port any more; it stays closed.
    pub async fn ignore_port(port: u32) -> Result<(), String> {
        in_dir(move |dir| tailscale::ignore_port(dir, port.try_into()?)).await
    }

    /// Lets its devices connect to these ports of this Mac, as in `5900, 21118`, and to no others. A new one is
    /// open to all of them.
    pub async fn set_ports(text: String) -> Result<(), String> {
        in_dir(move |dir| tailscale::set_ports(dir, &text)).await
    }

    /// Sets the port where its devices reach this Mac without a relay, as in `41641`: any that is free for an empty
    /// text.
    pub async fn set_direct_port(text: String) -> Result<(), String> {
        in_dir(move |dir| tailscale::set_direct_port(dir, &text)).await
    }

    /// Connects to the relays by a group or a node, or directly for an empty text. Turning it on or off starts the
    /// kernel anew.
    pub async fn set_relay(target: String) -> Result<(), String> {
        in_dir(move |dir| crate::rules::change(dir, |t| core_lib::tailscale::set_relay(t, &target))).await
    }

    /// Whether this Mac has an address of the internet for IPv6, with which devices come to it directly more easily.
    pub async fn has_ipv6() -> Result<bool, String> {
        in_dir(|_| Ok(core_lib::lan::has_public_ipv6())).await
    }

    /// Sets who runs the network: empty for Tailscale itself. Each has a login of its own.
    pub async fn set_server(address: String) -> Result<(), String> {
        in_dir(move |dir| tailscale::set_server(dir, &address)).await
    }

    /// Takes this Mac out of the network, and turns it off.
    pub async fn log_out() -> Result<(), String> {
        in_dir(tailscale::log_out).await
    }
}
