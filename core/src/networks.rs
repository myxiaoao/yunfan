//! What the user wants on some networks: another mode, another way for the main group, or both. A network
//! is known by the hardware address of its router: macOS tells the name of a Wi-Fi only to programs that
//! may know where the user is.

use crate::config::tag_prefix;
use crate::devices::mac;
use crate::ports::rename_node;
use crate::tr;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::Write;
use std::net::Ipv4Addr;
use std::process::{Command, Stdio};

const KEY: &str = "networks";
pub const MODES: [&str; 3] = ["rule", "global", "direct"];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Network {
    /// The hardware address of the router.
    pub router: String,
    pub name: String,
    /// One of [`MODES`], or empty to leave it.
    #[serde(default)]
    pub mode: String,
    /// The member the main group uses, or empty to leave it.
    #[serde(default)]
    pub outbound: String,
}

pub fn list(template: &Value) -> Vec<Network> {
    let all = template[KEY].as_array().into_iter().flatten();
    all.filter_map(|n| Network::deserialize(n).ok()).collect()
}

/// Puts one in the place of that with the same router, or after all others.
pub fn save(template: &mut Value, network: &Network) -> Result<()> {
    let network = Network { name: network.name.trim().to_owned(), ..network.clone() };
    if network.name.is_empty() {
        bail!(tr!("请填写网络名称", "Enter a name for the network"));
    }
    if network.mode.is_empty() && network.outbound.is_empty() {
        bail!(tr!("请选择模式或线路", "Choose a mode or a route"));
    }
    if !network.mode.is_empty() && !MODES.contains(&network.mode.as_str()) {
        bail!(tr!("没有这个模式：{}", "No such mode: {}", network.mode));
    }
    let mut all = list(template);
    match all.iter_mut().find(|n| n.router == network.router) {
        Some(same) => *same = network,
        None => all.push(network),
    }
    write(template, &all)
}

pub fn remove(template: &mut Value, router: &str) -> Result<()> {
    let mut all = list(template);
    all.retain(|n| n.router != router);
    write(template, &all)
}

fn write(template: &mut Value, all: &[Network]) -> Result<()> {
    let template = template.as_object_mut().context(tr!("模板格式错误", "The template is damaged"))?;
    match all.is_empty() {
        true => drop(template.shift_remove(KEY)),
        false => drop(template.insert(KEY.into(), json!(all))),
    }
    Ok(())
}

/// Takes out what is only for the app.
pub(crate) fn strip(config: &mut Value) {
    if let Some(config) = config.as_object_mut() {
        config.shift_remove(KEY);
    }
}

/// Follows a subscription's new name; whether a network used one of its nodes.
pub(crate) fn rename_subscription(template: &mut Value, old: &str, new: &str) -> bool {
    let (old, new) = (tag_prefix(old), tag_prefix(new));
    let all = template.get_mut(KEY).and_then(Value::as_array_mut).into_iter().flatten();
    all.filter_map(|network| rename_node(network, &old, &new).then_some(())).count() > 0
}

/// The router of the network this Mac is on; `None` without one, or before the system has talked to it.
pub fn router() -> Option<String> {
    let routes = Command::new("/usr/sbin/netstat").args(["-rn", "-f", "inet"]).output().ok()?;
    let routes = String::from_utf8_lossy(&routes.stdout).into_owned();
    let (address, interface) = gateway(&routes)?;
    hardware(&services().ok()?, address, interface)
}

/// The port of this Mac that leads to that network.
pub(crate) fn interface() -> Option<String> {
    way_out().map(|(_, interface)| interface)
}

/// The router, and what leads to it.
pub fn way_out() -> Option<(Ipv4Addr, String)> {
    let routes = Command::new("/usr/sbin/netstat").args(["-rn", "-f", "inet"]).output().ok()?;
    gateway(&String::from_utf8_lossy(&routes.stdout)).map(|(router, interface)| (router, interface.to_owned()))
}

/// From a line as `default  192.168.1.1  UGScg  en0`. The TUN has routes of its own beside it.
fn gateway(routes: &str) -> Option<(Ipv4Addr, &str)> {
    let own = |line| {
        let words: Vec<&str> = str::split_whitespace(line).collect();
        let interface = words.get(3).copied().filter(|i| words[0] == "default" && i.starts_with("en"))?;
        Some((words[1].parse().ok()?, interface))
    };
    routes.lines().find_map(own)
}

/// What the system says of each connection to a network. It also has the hardware address of the router:
/// the table of all neighbors is closed to an app that was not allowed to reach the local network.
fn services() -> std::io::Result<String> {
    let mut scutil = Command::new("/usr/sbin/scutil").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
    if let Some(mut input) = scutil.stdin.take() {
        input.write_all(b"show State:/Network/Service/[^/]+/IPv4 pattern\n")?;
    }
    Ok(String::from_utf8_lossy(&scutil.wait_with_output()?.stdout).into_owned())
}

/// Routers of two networks can have the same IP, so the interface has to be the same too.
fn hardware(services: &str, router: Ipv4Addr, interface: &str) -> Option<String> {
    let value = |service: &str, key: &str| {
        let mut fields = service.lines().filter_map(|l| l.trim().split_once(" : "));
        fields.find(|(k, _)| *k == key).map(|(_, value)| value.to_owned())
    };
    let is_own = |s: &&str| {
        value(s, "InterfaceName").as_deref() == Some(interface)
            && value(s, "ARPResolvedIPAddress") == Some(router.to_string())
    };
    mac(&value(services.split("State:/Network/Service/").find(is_own)?, "ARPResolvedHardwareAddress")?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn network(router: &str, mode: &str, outbound: &str) -> Network {
        Network { router: router.into(), name: " 公司 ".into(), mode: mode.into(), outbound: outbound.into() }
    }

    #[test]
    fn keeps_one_for_each_router() {
        let before = json!({ "outbounds": [], "route": {} });
        let mut t = before.clone();
        save(&mut t, &network("a", "direct", "")).unwrap();
        save(&mut t, &network("b", "", "A / n")).unwrap();
        save(&mut t, &network("a", "global", "")).unwrap();
        assert_eq!((list(&t).len(), list(&t)[0].mode.as_str(), list(&t)[0].name.as_str()), (2, "global", "公司"));
        assert!(save(&mut t, &network("c", "", "")).is_err() && save(&mut t, &network("c", "off", "")).is_err());
        assert!(rename_subscription(&mut t, "A", "B"));
        assert_eq!(list(&t)[1].outbound, "B / n");
        assert!(crate::config::build(&t, &[], &[]).unwrap().config.get(KEY).is_none());
        remove(&mut t, "a").unwrap();
        remove(&mut t, "b").unwrap();
        assert_eq!(t, before);
    }

    #[test]
    fn finds_the_router_beside_a_tun() {
        let routes = "Destination Gateway Flags Netif Expire\n\
                      default link#22 UCSg utun9\n\
                      default 192.168.1.1 UGScg en0\n\
                      default 10.0.0.1 UGScIg en7\n";
        assert_eq!(gateway(routes), Some((Ipv4Addr::new(192, 168, 1, 1), "en0")));
        assert_eq!(gateway("default link#22 UCSg utun9"), None);
    }

    #[test]
    fn finds_the_hardware_address_of_the_router() {
        let service = |interface: &str, mac: &str| {
            format!(
                "  State:/Network/Service/0A-1B/IPv4 : <dictionary> {{\n    ARPResolvedHardwareAddress : {mac}\n    \
                 ARPResolvedIPAddress : 192.168.1.1\n    Addresses : <array> {{\n      0 : 192.168.1.9\n    }}\n    \
                 InterfaceName : {interface}\n    Router : 192.168.1.1\n  }}\n"
            )
        };
        let vpn = "  State:/Network/Service/2C/IPv4 : <dictionary> {\n    InterfaceName : utun3\n  }\n";
        let all = format!(
            "<dictionary> {{\n{vpn}{}{}}}\n",
            service("en7", "00:1b:0c:0d:0e:02"),
            service("en0", "0:1b:c:d:e:1")
        );
        let router = Ipv4Addr::new(192, 168, 1, 1);
        assert_eq!(hardware(&all, router, "en0").as_deref(), Some("00:1b:0c:0d:0e:01"));
        assert_eq!(hardware(&all, router, "en7").as_deref(), Some("00:1b:0c:0d:0e:02"));
        assert_eq!(hardware(&all, Ipv4Addr::new(10, 0, 0, 1), "en0"), None);
    }
}
