//! The Tailscale network this Mac is in by way of the kernel.

use crate::{gateway, journal, kernel, settings};
use anyhow::Context;
use core_lib::api::{Api, Monitor};
use core_lib::destination::Destination;
use core_lib::process::is_used;
use core_lib::subscription::now;
use core_lib::tailscale::{self, Details, FOLDER, Link, Listed};
use core_lib::tr;
use serde_json::Value;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// More ports than these are no wish of anybody: some program looks for any that is open.
const MOST_ASKED: usize = 20;

/// A port of this Mac that a device of the network wanted, and was refused.
#[derive(Debug, Clone, PartialEq)]
pub struct Asked {
    pub port: u16,
    pub is_udp: bool,
    /// The device by its address, and by its name once that is known.
    pub from: String,
    pub name: Option<String>,
    /// Unix seconds of the last time.
    pub at: u64,
}

/// How long what is known of a device counts, unless it comes or goes: each has to be asked for by itself.
const KNOWN: Duration = Duration::from_secs(10 * 60);
/// So many are asked for at once.
const AT_ONCE: usize = 8;
static DETAILS: Mutex<Vec<(Listed, Details, Instant)>> = Mutex::new(vec![]);

/// The last first, each port once.
static ASKED: Mutex<Vec<Asked>> = Mutex::new(vec![]);

/// How this Mac stands with the network.
#[derive(Debug, Clone, PartialEq)]
pub enum State {
    Off,
    /// No kernel runs.
    Stopped,
    /// The keys are root's, and the kernel is not root any more.
    Locked,
    /// What the kernel says.
    Known(tailscale::State),
}

/// Whether the kernel can open the keys. It would not start at all with those of another.
pub fn is_open(dir: &Path) -> bool {
    settings::is_authorized(dir) || tailscale::is_own(&dir.join(FOLDER))
}

pub fn set_on(dir: &Path, on: bool) -> anyhow::Result<()> {
    settings::put_to_use(dir, |s| s.tailscale = on)?;
    journal::info(&if on {
        tr!("开启了 Tailscale", "Turned Tailscale on")
    } else {
        tr!("关闭了 Tailscale", "Turned Tailscale off")
    });
    Ok(())
}

pub fn state(dir: &Path) -> anyhow::Result<State> {
    if !settings::load(dir)?.tailscale {
        return Ok(State::Off);
    }
    let Ok(api) = kernel::api() else { return Ok(State::Stopped) };
    if !is_open(dir) {
        return Ok(State::Locked);
    }
    // One that was just turned on or off is not in the config yet, or not any more.
    let Ok(api) = client(dir, api) else { return Ok(State::Known(tailscale::State::default())) };
    Ok(State::Known(tailscale::state(&kernel::binary(dir), &api)?))
}

/// Takes this Mac out of the network, and turns it off: the kernel would ask for another login at once.
pub fn log_out(dir: &Path) -> anyhow::Result<()> {
    tailscale::log_out(&kernel::binary(dir), &client(dir, kernel::api()?)?)?;
    set_on(dir, false)
}

fn client(dir: &Path, api: Api) -> anyhow::Result<Api> {
    let config: Value = serde_json::from_slice(&std::fs::read(dir.join(kernel::CONFIG_FILE))?)?;
    let port = tailscale::port(&config).context(tr!("内核没有连接 Tailscale", "The kernel has no Tailscale"))?;
    Ok(Api { port, ..api })
}

/// Keeps what was refused, for the user to decide on.
pub fn note(to: &Destination) {
    let Ok(source) = to.source.parse::<SocketAddr>() else { return };
    // Anything else is not for this Mac.
    if !to.addresses.iter().any(|a| a.is_loopback()) {
        return;
    }
    let from = source.ip().to_string();
    let mut asked = kernel::lock(&ASKED);
    let name = asked.iter().find(|a| a.from == from).and_then(|a| a.name.clone());
    asked.retain(|a| a.port != to.port);
    asked.insert(0, Asked { port: to.port, is_udp: to.is_udp, from, name, at: now() });
    asked.truncate(MOST_ASKED);
}

/// The ports that wait for the user.
pub fn asked(dir: &Path) -> anyhow::Result<Vec<Asked>> {
    if kernel::lock(&ASKED).is_empty() {
        return Ok(vec![]);
    }
    let settings = settings::load(dir)?;
    if !settings.tailscale {
        kernel::lock(&ASKED).clear();
        return Ok(vec![]);
    }
    let template = kernel::load_template(dir)?;
    // Those of the app stay closed, so there is nothing to decide.
    let waits = |a: &Asked| {
        let is_known = settings.tailscale_ports.contains(&a.port) || settings.tailscale_ignored.contains(&a.port);
        !is_known && tailscale::read_ports(&template, &a.port.to_string()).is_ok()
    };
    kernel::lock(&ASKED).retain(waits);
    if kernel::lock(&ASKED).iter().any(|a| a.name.is_none()) {
        let devices = kernel::api().and_then(|api| tailscale::devices(&kernel::binary(dir), &client(dir, api)?));
        for device in devices.unwrap_or_default() {
            let mut asked = kernel::lock(&ASKED);
            let from = asked.iter_mut().filter(|a| a.from == device.address);
            from.for_each(|a| a.name = Some(tailscale::title(&device.name).to_owned()));
        }
    }
    Ok(kernel::lock(&ASKED).clone())
}

/// Opens one more port.
pub fn open_port(dir: &Path, port: u16) -> anyhow::Result<()> {
    let ports = settings::load(dir)?.tailscale_ports;
    let all: Vec<String> = ports.iter().chain([&port]).map(ToString::to_string).collect();
    set_ports(dir, &all.join(" "))
}

/// Lets the devices connect to these ports and to no others, also not any more.
pub fn set_ports(dir: &Path, text: &str) -> anyhow::Result<()> {
    let ports = tailscale::read_ports(&kernel::load_template(dir)?, text)?;
    let before = settings::load(dir)?.tailscale_ports;
    settings::put_to_use(dir, |s| {
        s.tailscale_ignored.retain(|port| !ports.contains(port));
        s.tailscale_ports.clone_from(&ports);
    })?;
    let closed: Vec<u16> = before.into_iter().filter(|port| !ports.contains(port)).collect();
    if !closed.is_empty()
        && let Ok(api) = kernel::api()
    {
        let is_closed = |host: &str| closed.iter().any(|port| host.ends_with(&format!(":{port}")));
        for connection in Monitor::new(api.clone()).poll()?.connections {
            if tailscale::is_let_in(&connection.rule) && is_closed(&connection.host) {
                api.close(Some(&connection.id))?;
            }
        }
    }
    Ok(())
}

/// Says nothing of a port any more; it stays closed.
pub fn ignore_port(dir: &Path, port: u16) -> anyhow::Result<()> {
    settings::change(dir, |s| {
        if !s.tailscale_ignored.contains(&port) {
            s.tailscale_ignored.push(port);
        }
    })
}

/// The devices of the network with what is known of them. Their traffic is as it was when they were asked for.
pub fn devices(dir: &Path) -> anyhow::Result<Vec<(Listed, Details)>> {
    let (binary, api) = (kernel::binary(dir), client(dir, kernel::api()?)?);
    let listed = tailscale::devices(&binary, &api)?;
    let known = |device: &Listed| {
        let details = kernel::lock(&DETAILS);
        details.iter().find(|(d, _, at)| d == device && at.elapsed() < KNOWN).map(|(_, details, _)| details.clone())
    };
    let news: Vec<&Listed> = listed.iter().filter(|d| known(d).is_none()).collect();
    for some in news.chunks(AT_ONCE) {
        std::thread::scope(|scope| {
            for device in some {
                scope.spawn(|| ask_for(&binary, &api, device));
            }
        });
    }
    kernel::lock(&DETAILS).retain(|(d, ..)| listed.contains(d));
    Ok(listed.into_iter().map(|d| (known(&d).unwrap_or_default(), d)).map(|(details, d)| (d, details)).collect())
}

/// The same for one, as it is now.
pub fn device(dir: &Path, name: &str) -> anyhow::Result<Option<(Listed, Details)>> {
    let (binary, api) = (kernel::binary(dir), client(dir, kernel::api()?)?);
    let Some(listed) = tailscale::devices(&binary, &api)?.into_iter().find(|d| d.name == name) else {
        return Ok(None);
    };
    let details = tailscale::details(&binary, &api, name)?;
    Ok(Some((listed, details)))
}

fn ask_for(binary: &Path, api: &Api, device: &Listed) {
    // One that went meanwhile is not listed the next time.
    let Ok(details) = tailscale::details(binary, api, &device.name) else { return };
    let mut all = kernel::lock(&DETAILS);
    all.retain(|(d, ..)| d.name != device.name);
    all.push((device.clone(), details, Instant::now()));
}

pub fn ping(dir: &Path, name: &str) -> anyhow::Result<Option<Link>> {
    tailscale::ping(&kernel::binary(dir), &client(dir, kernel::api()?)?, name)
}

/// The open ports that no program listens at.
pub fn unused_ports(dir: &Path) -> anyhow::Result<Vec<u16>> {
    let open = settings::load(dir)?.tailscale_ports;
    Ok(open.into_iter().filter(|port| !is_used(*port)).collect())
}

pub fn set_awake(dir: &Path, on: bool) -> anyhow::Result<()> {
    settings::change(dir, |s| s.tailscale_awake = on)?;
    gateway::note_settings(dir);
    gateway::keep_awake(kernel::is_wanted());
    Ok(())
}
