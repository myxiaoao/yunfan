//! The Tailscale network this Mac is in by way of the kernel.

use crate::{journal, kernel, records, settings, taildrop};
use anyhow::{Context, bail};
use core_lib::api::{Api, Connection, Monitor};
use core_lib::callers::Callers;
use core_lib::destination::Destination;
use core_lib::devices::{self, Device};
use core_lib::standing::{Standing, Watch};
use core_lib::subscription::now;
use core_lib::tailscale::{self, Details, FOLDER, Guest, Link, Listed, Only};
use core_lib::tr;
use core_lib::traffic::date;
use serde_json::Value;
use std::net::{IpAddr, SocketAddr};
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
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
/// In seconds: a device that was away for longer than it is looked at while it stays is news again.
const TOLD_AGAIN: u64 = 6 * 60;
static DETAILS: Mutex<Vec<(Listed, Details, Instant)>> = Mutex::new(vec![]);

/// The last first, each port of a device once.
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
    settings::put_to_use(dir, |s| s.tailscale = on)
}

/// The network that the settings are for by now, as [`enter`] left them.
pub fn entered(dir: &Path) -> anyhow::Result<String> {
    Ok(settings::load(dir)?.tailscale_network)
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

/// What the log has of the way there, and when to look again.
static WATCH: Mutex<Option<(Watch, Instant)>> = Mutex::new(None);
static LOOKING: AtomicBool = AtomicBool::new(false);

/// The kernel connects anew.
pub fn connects() {
    let now = Instant::now();
    *kernel::lock(&WATCH) = Some((Watch::new(now), now));
}

/// To be called often while a kernel runs: it notes in the log when the network is there and when it is not.
pub fn follow(dir: &Path) {
    let due = kernel::lock(&WATCH).as_ref().map(|(_, next)| *next).filter(|next| *next <= Instant::now());
    if due.is_none() || LOOKING.swap(true, Ordering::Relaxed) {
        return;
    }
    let dir = dir.to_owned();
    std::thread::spawn(move || {
        let _looking = kernel::Finally(|| LOOKING.store(false, Ordering::Relaxed));
        let (standing, network, listed) = standing(&dir);
        if standing == Standing::On {
            let _ = enter(&dir, &network).and_then(|()| note_arrivals(&dir, &listed));
            // Those that could not be saved before, and those whose line in the log was missed.
            taildrop::bring(&dir);
        }
        // One that began meanwhile has nothing to do with what was found.
        if let Some((watch, next)) = kernel::lock(&WATCH).as_mut().filter(|(_, next)| Some(*next) == due) {
            let now = Instant::now();
            match watch.note(standing, now) {
                Some(note) if note.is_problem => journal::warn(&note.text),
                Some(note) => journal::info(&note.text),
                None => {}
            }
            *next = now + watch.pause(now);
        }
    });
}

/// How it stands, with its name and its devices when it is there.
fn standing(dir: &Path) -> (Standing, String, Vec<Listed>) {
    let standing = match state(dir) {
        Ok(State::Off) => Standing::Off,
        Ok(State::Locked) => Standing::Locked,
        Ok(State::Known(known)) => match known.state.as_str() {
            // It says so also while the server cannot be reached.
            "Running" => {
                let listed = list(dir).unwrap_or_default();
                let is_online = listed.iter().any(|d| d.is_own && d.is_online);
                return (if is_online { Standing::On } else { Standing::Connecting }, known.network, listed);
            }
            "NeedsLogin" => Standing::Login,
            "NeedsMachineAuth" => Standing::Approval,
            _ => Standing::Connecting,
        },
        // The kernel may be about to start or to load its config again.
        Ok(State::Stopped) | Err(_) => Standing::Connecting,
    };
    (standing, String::new(), vec![])
}

fn list(dir: &Path) -> anyhow::Result<Vec<Listed>> {
    tailscale::devices(&kernel::binary(dir), &client(dir, kernel::api()?)?)
}

/// Devices that came to the network and that nobody was told of.
static ARRIVED: Mutex<Vec<Listed>> = Mutex::new(vec![]);

/// Whoever is in the network can use what is open to all, so the user is to know of each new one.
fn note_arrivals(dir: &Path, listed: &[Listed]) -> anyhow::Result<()> {
    let known = settings::load(dir)?.tailscale_known;
    let is_new = |d: &&Listed| !d.is_own && !known.iter().flatten().any(|a| *a == d.address);
    let new: Vec<Listed> = listed.iter().filter(is_new).cloned().collect();
    if known.is_some() && new.is_empty() {
        return Ok(());
    }
    settings::change(dir, |s| s.tailscale_known.get_or_insert_default().extend(new.iter().map(|d| d.address.clone())))?;
    // Those there from the start are none.
    if known.is_some() {
        for device in &new {
            let name = tailscale::title(&device.name);
            journal::info(&tr!("Tailscale 网络里有新设备「{name}」", "New device in the Tailscale network: “{name}”"));
        }
        kernel::lock(&ARRIVED).extend(new);
    }
    Ok(())
}

/// The new devices since the last time.
pub fn arrived() -> Vec<Listed> {
    std::mem::take(&mut kernel::lock(&ARRIVED))
}

/// The device a connection comes from, by its address.
fn caller(connection: &Connection) -> Option<String> {
    let address = connection.source.parse::<SocketAddr>().ok()?.ip().to_string();
    tailscale::is_of_tailnet(&address).then_some(address)
}

static CALLERS: Mutex<Callers> = Mutex::new(Callers::new());
/// How the devices were reached while they were connected, by their names, and when in Unix seconds.
static LINKS: Mutex<Vec<(String, Link, u64)>> = Mutex::new(vec![]);

/// To be called with all connections while a kernel runs: it keeps, and has in the log, how the devices that are
/// connected are reached. Whoever wonders later why it was slow cannot ask a phone any more.
pub fn follow_links(dir: &Path, connections: &[Connection]) {
    let connected: Vec<String> = connections.iter().filter_map(caller).collect();
    for address in kernel::lock(&CALLERS).due(&connected, Instant::now()) {
        let dir = dir.to_owned();
        std::thread::spawn(move || note_link(&dir, &address));
    }
}

fn note_link(dir: &Path, address: &str) -> anyhow::Result<()> {
    let of = |(listed, details): &(Listed, Details)| {
        listed.address == address || details.addresses.iter().any(|a| a == address)
    };
    let Some((device, _)) = devices(dir)?.into_iter().find(of) else { return Ok(()) };
    let Some(link) = ping(dir, &device.name)? else { return Ok(()) };
    let (name, delay) = (tailscale::title(&device.name), link.delay.as_millis().max(1));
    let text = if link.is_direct {
        tr!(
            "Tailscale 设备「{name}」连着，直连，延迟 {delay} ms",
            "Tailscale device “{name}” is connected directly, {delay} ms"
        )
    } else {
        let relay = &link.via;
        tr!(
            "Tailscale 设备「{name}」连着，经中继 {relay}，延迟 {delay} ms",
            "Tailscale device “{name}” is connected through the relay {relay}, {delay} ms"
        )
    };
    let mut links = kernel::lock(&LINKS);
    let before = links.iter().position(|(n, ..)| *n == device.name).map(|i| links.swap_remove(i));
    // One that stays as it is has been told of.
    let way = |l: &Link| (l.is_direct, if l.is_direct { String::new() } else { l.via.clone() });
    if before.is_none_or(|(_, before, at)| way(&before) != way(&link) || now().saturating_sub(at) > TOLD_AGAIN) {
        journal::info(&text);
    }
    links.push((device.name, link, now()));
    Ok(())
}

/// How a device was reached while it was connected, and when.
pub fn last_link(name: &str) -> Option<(Link, u64)> {
    kernel::lock(&LINKS).iter().find(|(n, ..)| n == name).map(|(_, link, at)| (link.clone(), *at))
}

/// Whether one of its devices has a connection to this Mac or through it.
pub fn has_visitors(dir: &Path) -> bool {
    let is_from = |c: &Connection| caller(c).is_some();
    let connections = || Some(Monitor::new(kernel::api().ok()?).poll().ok()?.connections);
    settings::load(dir).is_ok_and(|s| s.serves_tailnet()) && connections().is_some_and(|all| all.iter().any(is_from))
}

/// Drops what is known of the devices of a network this Mac leaves.
fn forget() {
    kernel::lock(&ASKED).clear();
    kernel::lock(&ARRIVED).clear();
    kernel::lock(&DETAILS).clear();
    kernel::lock(&LINKS).clear();
}

/// Has what the devices may use here be that of the network this Mac is in now.
fn enter(dir: &Path, network: &str) -> anyhow::Result<()> {
    let settings = settings::load(dir)?;
    let key = format!("{} {network}", settings.tailscale_server);
    // Some servers give theirs no name. One that has it keeps it when the kernel does not tell it for once.
    if settings.tailscale_network == key || (network.is_empty() && !settings.tailscale_network.is_empty()) {
        return Ok(());
    }
    if !settings.tailscale_network.is_empty() {
        forget();
    }
    let mut is_other = false;
    settings::put_to_use(dir, |s| is_other = s.enter_tailnet(&key))?;
    if is_other { crate::rules::change(dir, devices::forget_tailnet) } else { Ok(()) }
}

/// Who runs the network. Each has devices of its own.
pub fn set_server(dir: &Path, address: &str) -> anyhow::Result<()> {
    let server = tailscale::server(address)?;
    if settings::load(dir)?.tailscale_server == server {
        return Ok(());
    }
    forget();
    settings::put_to_use(dir, |s| {
        s.tailscale_server = server;
        s.leave_tailnet();
    })
}

/// What this Mac has of a device by itself.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Own {
    /// What it sent and received through this Mac today.
    pub moved: (u64, u64),
    /// Where all of it goes, as rules say it; empty for one that goes by the rules.
    pub way: String,
}

/// The same for these addresses of each.
pub fn own_of(dir: &Path, all: &[&[String]]) -> anyhow::Result<Vec<Own>> {
    let visits = records::with(dir, |r| r.traffic.devices(&date(0), &date(0)));
    let ways = devices::list(&kernel::load_template(dir)?);
    let own = |addresses: &&[String]| {
        let moved = addresses.iter().filter_map(|a| visits.get(a)).map(|v| v.moved);
        Own {
            moved: moved.fold((0, 0), |sum, m| (sum.0 + m.0, sum.1 + m.1)),
            way: ways.iter().find(|d| addresses.contains(&d.key)).map(|d| d.outbound.clone()).unwrap_or_default(),
        }
    };
    Ok(all.iter().map(own).collect())
}

/// Sends all that a device has go through this Mac one way, or by the rules with an empty `target`.
pub fn set_way(dir: &Path, name: &str, target: &str) -> anyhow::Result<()> {
    let found = self::devices(dir)?.into_iter().find(|(d, _)| d.name == name);
    let (listed, details) = found.context(tr!("网络里没有这台设备", "This device is not in the network"))?;
    // With one of its addresses alone, the rest of its traffic would go another way.
    if details.addresses.is_empty() {
        bail!(tr!(
            "暂时查不到这台设备的地址，请稍后再试",
            "The addresses of this device are not known now. Try again later"
        ));
    }
    let also = details.addresses.into_iter().filter(|a| *a != listed.address).collect();
    let device = Device { key: listed.address, also, outbound: target.into(), ..Device::default() };
    crate::rules::change(dir, |t| devices::save(t, &device))
}

/// Takes this Mac out of the network, and turns it off: the kernel would ask for another login at once.
pub fn log_out(dir: &Path) -> anyhow::Result<()> {
    tailscale::log_out(&kernel::binary(dir), &client(dir, kernel::api()?)?)?;
    // The next login may be in another network.
    forget();
    settings::put_to_use(dir, |s| {
        s.tailscale = false;
        s.leave_tailnet();
    })
}

pub fn client(dir: &Path, api: Api) -> anyhow::Result<Api> {
    let config: Value = serde_json::from_slice(&std::fs::read(dir.join(kernel::CONFIG_FILE))?)?;
    let port = tailscale::port(&config).context(tr!("内核没有连接 Tailscale", "The kernel has no Tailscale"))?;
    Ok(Api { port, ..api })
}

/// Keeps what was refused, for the user to decide on.
pub fn note(to: &Destination) {
    let Ok(source) = to.source.parse::<SocketAddr>() else { return };
    // Anything else is not for this Mac. More addresses are those of a name, which may lead here by mistake.
    if !to.addresses.first().is_some_and(|a| a.is_loopback()) {
        return;
    }
    let from = source.ip().to_string();
    let mut asked = kernel::lock(&ASKED);
    let name = asked.iter().find(|a| a.from == from).and_then(|a| a.name.clone());
    asked.retain(|a| (a.port, &a.from) != (to.port, &from));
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
        let is_in = |from| tailscale::lets_in(&settings.tailscale_ports, &settings.tailscale_only, a.port, from);
        let is_known = a.from.parse().is_ok_and(is_in) || settings.tailscale_ignored.contains(&a.port);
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

/// Lets a device that asked connect to a port, and no other by that.
pub fn allow(dir: &Path, port: u16, from: &str) -> anyhow::Result<()> {
    tailscale::read_ports(&kernel::load_template(dir)?, &port.to_string())?;
    // A notification stays when this Mac is in another network, where the address is of somebody else.
    if !kernel::lock(&ASKED).iter().any(|a| a.port == port && a.from == from) {
        bail!(tr!(
            "这个请求已经过期。设备再次连接时会重新询问",
            "This request is over. You are asked again when the device connects again"
        ));
    }
    let guest = guest(dir, from.parse()?);
    change_ports(dir, |ports, only| {
        if !ports.contains(&port) {
            ports.push(port);
            ports.sort_unstable();
            only.insert(port, vec![guest]);
        } else if let Some(guests) = only.get_mut(&port) {
            guests.retain(|g| !g.addresses.iter().any(|a| guest.addresses.contains(a)));
            guests.push(guest);
        }
    })
}

/// Lets the devices connect to these ports and to no others, also not any more. A new one is for all.
pub fn set_ports(dir: &Path, text: &str) -> anyhow::Result<()> {
    let wanted = tailscale::read_ports(&kernel::load_template(dir)?, text)?;
    change_ports(dir, |ports, _| *ports = wanted)
}

/// Opens a port to the devices with these addresses only, or to all with `None`.
pub fn set_guests(dir: &Path, port: u16, addresses: Option<&[String]>) -> anyhow::Result<()> {
    let before = settings::load(dir)?.tailscale_only.remove(&port).unwrap_or_default();
    let guest_at = |address: &String| {
        let address: IpAddr = address.parse()?;
        // One that is not in the network any more is only known from before.
        let known = before.iter().find(|g| g.addresses.contains(&address)).cloned();
        anyhow::Ok(known.unwrap_or_else(|| guest(dir, address)))
    };
    let guests = addresses.map(|all| all.iter().map(guest_at).collect::<anyhow::Result<Vec<_>>>()).transpose()?;
    change_ports(dir, |_, only| match guests {
        Some(guests) => drop(only.insert(port, guests)),
        None => drop(only.remove(&port)),
    })
}

/// The device at an address with all it has: it can use any of them.
fn guest(dir: &Path, address: IpAddr) -> Guest {
    let text = address.to_string();
    let found = devices(dir)
        .unwrap_or_default()
        .into_iter()
        .find(|(listed, details)| listed.address == text || details.addresses.contains(&text));
    let Some((listed, details)) = found else { return Guest { name: text, addresses: vec![address] } };
    let mut addresses: Vec<IpAddr> = details.addresses.iter().filter_map(|a| a.parse().ok()).collect();
    if !addresses.contains(&address) {
        addresses.push(address);
    }
    Guest { name: tailscale::title(&listed.name).to_owned(), addresses }
}

/// Changes who may connect to what, and ends the connections of those that may not any more.
fn change_ports(dir: &Path, f: impl FnOnce(&mut Vec<u16>, &mut Only)) -> anyhow::Result<()> {
    settings::put_to_use(dir, |s| {
        f(&mut s.tailscale_ports, &mut s.tailscale_only);
        s.tailscale_only.retain(|port, _| s.tailscale_ports.contains(port));
        s.tailscale_ignored.retain(|port| !s.tailscale_ports.contains(port));
    })?;
    close_refused(dir)?;
    // The kernel takes a moment to read the ports, and lets in who comes meanwhile.
    let dir = dir.to_owned();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(2));
        close_refused(&dir)
    });
    Ok(())
}

fn close_refused(dir: &Path) -> anyhow::Result<()> {
    let Ok(api) = kernel::api() else { return Ok(()) };
    let settings = settings::load(dir)?;
    let may = |connection: &Connection| {
        let to = Destination::from_pair(&connection.host);
        let from = connection.source.parse::<SocketAddr>().ok().map(|a| a.ip());
        from.is_none_or(|from| tailscale::lets_in(&settings.tailscale_ports, &settings.tailscale_only, to.port, from))
    };
    let all = Monitor::new(api.clone()).poll()?.connections.into_iter();
    let refused = all.filter(|c| tailscale::is_let_in(&c.rule) && !may(c));
    // One that cannot be closed is no reason to leave the others.
    let results: Vec<_> = refused.map(|c| api.close(Some(&c.id))).collect();
    results.into_iter().collect()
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

/// This Mac as the network has it now.
pub fn own(dir: &Path) -> anyhow::Result<Option<(Listed, Details)>> {
    let (binary, api) = (kernel::binary(dir), client(dir, kernel::api()?)?);
    let Some(listed) = tailscale::devices(&binary, &api)?.into_iter().find(|d| d.is_own) else { return Ok(None) };
    let details = tailscale::details(&binary, &api, &listed.name)?;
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

/// Shares these networks around this Mac with the devices.
pub fn set_networks(dir: &Path, text: &str) -> anyhow::Result<()> {
    let networks = tailscale::read_networks(text)?;
    settings::put_to_use(dir, |s| s.tailscale_networks = networks)
}

/// Connects to the relays by a group or a node, or directly for an empty `target`. One that leads to none of them would
/// leave this Mac out of reach for who is away, so it is tried first.
pub fn set_relay(dir: &Path, target: &str) -> anyhow::Result<()> {
    let region = if target.is_empty() { None } else { Some(nearest_relay(target)?) };
    crate::rules::change(dir, |t| tailscale::set_relay(t, target, region))
}

fn nearest_relay(target: &str) -> anyhow::Result<u32> {
    let found = kernel::probe()?.nearest_relay(target)?;
    found.context(tr!(
        "经「{target}」连不上 Tailscale 的中继，没有修改。请换一条线路",
        "Tailscale’s relays cannot be reached through “{target}”, so nothing was changed. Choose another route"
    ))
}

/// Sets where the devices reach this Mac without a relay.
pub fn set_direct_port(dir: &Path, text: &str) -> anyhow::Result<()> {
    let port = tailscale::read_direct_port(text)?;
    settings::put_to_use(dir, |s| s.tailscale_direct_port = port)
}

pub fn set_awake(dir: &Path, on: bool) -> anyhow::Result<()> {
    settings::change(dir, |s| s.tailscale_awake = on)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_of_devices_that_came_later() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let device = |name: &str, last: u8| Listed {
            name: format!("{name}.example.ts.net"),
            address: format!("100.64.0.{last}"),
            is_online: true,
            is_own: last == 1,
        };
        let mut listed = vec![device("mac", 1), device("nas", 2)];
        let new = |listed: &[Listed]| {
            note_arrivals(dir, listed).unwrap();
            arrived().iter().map(|d| tailscale::title(&d.name).to_owned()).collect::<Vec<_>>()
        };
        // Those there at the first look are the user's own.
        assert!(new(&listed).is_empty());
        listed.push(device("phone", 3));
        assert_eq!(new(&listed), ["phone"]);
        assert!(new(&listed).is_empty());
        // One that is away for a while is no news when it is back.
        assert!(new(&listed[..2]).is_empty() && new(&listed).is_empty());
        assert_eq!(settings::load(dir).unwrap().tailscale_known.unwrap(), ["100.64.0.2", "100.64.0.3"]);
    }
}
