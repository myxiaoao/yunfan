//! What the user wants on some networks: another mode, another way for the main group, or both. A network
//! is known by the hardware address of its router: macOS tells the name of a Wi-Fi only to programs that
//! may know where the user is.

use crate::config::tag_prefix;
use crate::devices::neighbors;
use crate::ports::rename_node;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::net::Ipv4Addr;
use std::process::Command;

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
        bail!("请填写网络名称");
    }
    if network.mode.is_empty() && network.outbound.is_empty() {
        bail!("请选择模式或线路");
    }
    if !network.mode.is_empty() && !MODES.contains(&network.mode.as_str()) {
        bail!("没有这个模式：{}", network.mode);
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
    let template = template.as_object_mut().context("模板格式错误")?;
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

/// The router of the network this Mac is on; `None` without one, or before it has been talked to.
pub fn router() -> Option<String> {
    let output = Command::new("/usr/sbin/netstat").args(["-rn", "-f", "inet"]).output().ok()?;
    neighbors().remove(&gateway(&String::from_utf8_lossy(&output.stdout))?)
}

/// From a line as `default  192.168.1.1  UGScg  en0`. The TUN has routes of its own beside it.
fn gateway(routes: &str) -> Option<Ipv4Addr> {
    let own = |line: &str| {
        let words: Vec<&str> = line.split_whitespace().collect();
        let is_own = words.first() == Some(&"default") && words.get(3).is_some_and(|i| i.starts_with("en"));
        is_own.then(|| words[1].parse().ok()).flatten()
    };
    routes.lines().find_map(own)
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
        assert_eq!(gateway(routes), Some(Ipv4Addr::new(192, 168, 1, 1)));
        assert_eq!(gateway("default link#22 UCSg utun9"), None);
    }
}
