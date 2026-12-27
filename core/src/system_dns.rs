//! The system's own DNS servers. Under a TUN the kernel answers what is asked of a public one; what goes to
//! the router stays in the local network, and never meets the kernel.

use crate::networks;
use crate::system_proxy::Tool;
use anyhow::Result;
use std::collections::BTreeMap;
use std::io::Write;
use std::net::IpAddr;
use std::process::{Command, Stdio};

/// What the system asks instead. It works without the kernel too, should the app be killed.
const PUBLIC: &str = "223.5.5.5";
/// Another of the same kind, to stand beside it for a moment.
const OTHER: &str = "223.6.6.6";

/// The servers of the network services that were changed, as they were; empty for those of the network.
pub type Before = BTreeMap<String, Vec<String>>;

/// Whether the system asks the router, or another server of the local network.
pub fn is_local() -> bool {
    let run = || -> std::io::Result<String> {
        let mut scutil = Command::new("/usr/sbin/scutil").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
        if let Some(mut input) = scutil.stdin.take() {
            input.write_all(b"show State:/Network/Global/DNS\n")?;
        }
        Ok(String::from_utf8_lossy(&scutil.wait_with_output()?.stdout).into_owned())
    };
    run().ok().and_then(|text| first_server(&text)).is_some_and(is_private)
}

/// The server that the local network gave this Mac, when that is one of its own.
pub fn of_network() -> Option<IpAddr> {
    let mut tool = Command::new("/usr/sbin/ipconfig");
    let output = tool.args(["getoption", &networks::interface()?, "domain_name_server"]).output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.lines().next()?.trim().parse().ok().filter(|a| is_private(*a))
}

/// The one the system asks first.
fn first_server(text: &str) -> Option<IpAddr> {
    let (_, servers) = text.split_once("ServerAddresses : <array> {")?;
    let (_, first) = servers.lines().find_map(|l| l.trim().split_once("0 : "))?;
    first.split('%').next()?.parse().ok()
}

fn is_private(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(a) => a.is_private() || a.is_link_local(),
        IpAddr::V6(a) => a.is_unique_local() || a.is_unicast_link_local(),
    }
}

/// Has the network services ask a public server where they ask a local one or that of the network. Adds
/// those it changes to `before`, and has `keep` store that first. With `only_new` it leaves out those that are
/// there already: the user changed them since.
pub(crate) fn take(run: Tool, before: &mut Before, keep: impl Fn(&Before) -> Result<()>, only_new: bool) -> Result<()> {
    for service in parse_services(&run(&["-listnetworkserviceorder"])?, false) {
        if only_new && before.contains_key(&service) {
            continue;
        }
        let servers = parse_servers(&run(&["-getdnsservers", &service])?);
        if needs_change(&servers) {
            before.insert(service.clone(), servers);
            keep(before)?;
            run(&["-setdnsservers", &service, PUBLIC])?;
        }
    }
    Ok(())
}

/// Has the system forget the answers it keeps, by a change of the servers of the network in use that lasts as
/// long as `wait`. Without a kernel it got false ones for blocked sites, and would go on with them for minutes.
/// Nothing else clears them without the rights of an administrator. The servers are in `before` meanwhile, as in
/// [`take`].
pub(crate) fn forget(
    run: Tool,
    device: &str,
    before: &mut Before,
    keep: impl Fn(&Before) -> Result<()>,
    wait: impl Fn(),
) -> Result<()> {
    let text = run(&["-listnetworkserviceorder"])?;
    let Some(service) = parse_ports(&text, false).into_iter().find(|(_, d)| d == device).map(|(name, _)| name) else {
        return Ok(());
    };
    let servers = parse_servers(&run(&["-getdnsservers", &service])?);
    // One that was taken already has what the user had there, which is to stay.
    let is_new = !before.contains_key(&service);
    if is_new {
        before.insert(service.clone(), servers.clone());
        keep(before)?;
    }
    let set = |servers: &[String]| run(&[&["-setdnsservers", service.as_str()], &arguments(servers)[..]].concat());
    set(&passing(&servers))?;
    wait();
    set(&servers)?;
    if is_new {
        before.remove(&service);
    }
    Ok(())
}

/// What stands for a moment in the place of these servers.
fn passing(servers: &[String]) -> Vec<String> {
    let other = if servers.iter().any(|s| s == PUBLIC) { OTHER } else { PUBLIC };
    servers.iter().cloned().chain([other.to_owned()]).collect()
}

/// Whether the app set these, where there were those `before`.
fn is_ours(servers: &[String], before: &[String]) -> bool {
    servers == [PUBLIC] || servers == passing(&[PUBLIC.to_owned()]) || servers == passing(before)
}

/// Undoes that where nobody changed them since. What was given back leaves `before`; a service that is not
/// there now stays for the day it is.
pub(crate) fn give_back(run: Tool, before: &mut Before) -> Result<()> {
    let there = parse_services(&run(&["-listnetworkserviceorder"])?, true);
    for service in there {
        let Some(servers) = before.get(&service) else { continue };
        if is_ours(&parse_servers(&run(&["-getdnsservers", &service])?), servers) {
            run(&[&["-setdnsservers", service.as_str()], &arguments(servers)[..]].concat())?;
        }
        before.remove(&service);
    }
    Ok(())
}

/// The tool has a word for no servers.
fn arguments(servers: &[String]) -> Vec<&str> {
    if servers.is_empty() { vec!["Empty"] } else { servers.iter().map(String::as_str).collect() }
}

fn needs_change(servers: &[String]) -> bool {
    let first = servers.first().and_then(|s| s.parse().ok());
    servers.is_empty() || first.is_some_and(is_private)
}

fn parse_services(text: &str, with_those_off: bool) -> Vec<String> {
    parse_ports(text, with_those_off).into_iter().map(|(name, _)| name).collect()
}

/// The services of real network ports, with their devices: a VPN has servers of its own for good reason.
fn parse_ports(text: &str, with_those_off: bool) -> Vec<(String, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let service = |pair: &[&str]| {
        let (_, device) = pair[1].strip_prefix("(Hardware Port: ")?.trim_end_matches(')').rsplit_once(", Device: ")?;
        let (number, name) = pair[0].split_once(") ")?;
        // A star in place of the number marks one that is off.
        let is_on = with_those_off || number.strip_prefix('(')?.parse::<u32>().is_ok();
        (device.starts_with("en") && is_on).then(|| (name.to_owned(), device.to_owned()))
    };
    lines.windows(2).filter_map(service).collect()
}

/// One to a line, or a sentence when there are none.
fn parse_servers(text: &str) -> Vec<String> {
    text.lines().map(str::trim).filter(|l| l.parse::<IpAddr>().is_ok()).map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

    #[test]
    fn knows_whether_the_router_is_asked() {
        let text = |first: &str| {
            format!(
                "<dictionary> {{\n  SearchDomains : <array> {{\n    0 : lan\n  }}\n  ServerAddresses : <array> {{\n    0 : {first}\n    1 : 192.168.1.1\n  }}\n}}\n"
            )
        };
        let is_local = |first: &str| first_server(&text(first)).is_some_and(is_private);
        assert!(is_local("192.168.1.1") && is_local("fe80::1%en0"));
        assert!(!is_local("223.5.5.5") && !is_local("2400:3200::1"));
        assert_eq!(first_server("No such key\n"), None);
    }

    #[test]
    fn changes_only_real_ports_that_need_it() {
        let text = "An asterisk (*) denotes that a network service is disabled.\n\
                    (1) USB LAN (2)\n(Hardware Port: USB LAN, Device: en7)\n\n\
                    (*) Wi-Fi\n(Hardware Port: Wi-Fi, Device: en0)\n\n\
                    (3) Work\n(Hardware Port: com.example.vpn, Device: )\n\n\
                    (4) Thunderbolt Bridge\n(Hardware Port: Thunderbolt Bridge, Device: bridge0)\n";
        assert_eq!(parse_services(text, false), ["USB LAN (2)"]);
        assert_eq!(parse_services(text, true), ["USB LAN (2)", "Wi-Fi"]);
        let servers = |text: &str| parse_servers(text);
        assert!(needs_change(&servers("There aren't any DNS Servers set on Wi-Fi.\n")));
        assert!(needs_change(&servers("192.168.1.1\n1.1.1.1\n")));
        assert!(!needs_change(&servers("1.1.1.1\n192.168.1.1\n")));
        assert_eq!((arguments(&[]), arguments(&["10.0.0.1".into()])), (vec!["Empty"], vec!["10.0.0.1"]));
    }

    #[test]
    fn gives_back_what_there_was() {
        let mac = Mutex::new(BTreeMap::from([("Wi-Fi", vec!["192.168.1.1".to_owned()]), ("LAN", vec![])]));
        let is_wifi_there = AtomicBool::new(true);
        let run = |args: &[&str]| {
            let mut all = mac.lock().unwrap();
            Ok(match args[0] {
                "-listnetworkserviceorder" => {
                    let wifi = if is_wifi_there.load(Relaxed) {
                        "(1) Wi-Fi\n(Hardware Port: Wi-Fi, Device: en0)\n"
                    } else {
                        ""
                    };
                    format!("{wifi}(2) LAN\n(Hardware Port: LAN, Device: en7)\n")
                }
                "-getdnsservers" => all[args[1]].join("\n"),
                _ => {
                    let servers = args[2..].iter().filter(|a| **a != "Empty").map(|a| a.to_string()).collect();
                    *all.get_mut(args[1]).unwrap() = servers;
                    String::new()
                }
            })
        };
        let (was, mut before) = (mac.lock().unwrap().clone(), Before::new());
        let was_noted: Before = was.iter().map(|(name, servers)| (name.to_string(), servers.clone())).collect();
        take(&run, &mut before, |_| Ok(()), false).unwrap();
        assert!(mac.lock().unwrap().values().all(|s| s == &[PUBLIC]));
        // The adapter is unplugged meanwhile, so it waits.
        is_wifi_there.store(false, Relaxed);
        give_back(&run, &mut before).unwrap();
        assert_eq!(before.keys().collect::<Vec<_>>(), ["Wi-Fi"]);
        is_wifi_there.store(true, Relaxed);
        give_back(&run, &mut before).unwrap();
        assert!(before.is_empty());
        assert_eq!(*mac.lock().unwrap(), was);

        // A change that lasts for a moment leaves nothing, whether they were taken or not.
        let now = |name: &str| mac.lock().unwrap()[name].clone();
        let changed = |name: &'static str| move |servers: Vec<String>| assert_eq!(now(name), servers);
        let list = |all: &[&str]| all.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        forget(&run, "en0", &mut before, |_| Ok(()), || changed("Wi-Fi")(list(&["192.168.1.1", PUBLIC]))).unwrap();
        forget(&run, "en7", &mut before, |_| Ok(()), || changed("LAN")(list(&[PUBLIC]))).unwrap();
        forget(&run, "en9", &mut before, |_| Ok(()), || panic!("there is no such port")).unwrap();
        assert!(before.is_empty() && *mac.lock().unwrap() == was);
        take(&run, &mut before, |_| Ok(()), false).unwrap();
        forget(&run, "en0", &mut before, |_| Ok(()), || changed("Wi-Fi")(list(&[PUBLIC, OTHER]))).unwrap();
        assert_eq!((now("Wi-Fi"), &before), (list(&[PUBLIC]), &was_noted));
        // Cut off in between, it is given back as well.
        for passing in [list(&[PUBLIC, OTHER]), list(&["192.168.1.1", PUBLIC])] {
            mac.lock().unwrap().insert("Wi-Fi", passing);
            before = was_noted.clone();
            give_back(&run, &mut before).unwrap();
            assert_eq!(*mac.lock().unwrap(), was);
        }
        // An adapter that is there only since is taken over too, and none that the user changed since.
        before = Before::from([("LAN".to_owned(), vec![])]);
        mac.lock().unwrap().insert("LAN", list(&["10.0.0.1"]));
        take(&run, &mut before, |_| Ok(()), true).unwrap();
        assert_eq!((now("Wi-Fi"), now("LAN"), before.len()), (list(&[PUBLIC]), list(&["10.0.0.1"]), 2));
        *mac.lock().unwrap() = was.clone();
        // What the user set since stays.
        mac.lock().unwrap().insert("Wi-Fi", list(&["10.0.0.1"]));
        give_back(&run, &mut was_noted.clone()).unwrap();
        assert_eq!(now("Wi-Fi"), ["10.0.0.1"]);
    }
}
