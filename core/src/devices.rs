//! Other devices of the network with a way of their own: all that one sends goes through one group or
//! node, or nowhere, whatever the rules and the mode say. The template keeps them under a key of the
//! app's own.

use crate::config::{is_added, tag_prefix};
use crate::groups;
use crate::ports::rename_node;
use crate::rules::{self, REJECT, rules_mut, target};
use crate::tr;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::net::Ipv4Addr;
use std::process::Command;

const KEY: &str = "devices";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Device {
    /// Its hardware address, which stays when the network gives it another IP, or its IP when that one
    /// is not known.
    pub key: String,
    #[serde(default)]
    pub name: String,
    /// Where all of it goes, as rules say it; empty for one that goes by the rules.
    #[serde(default)]
    pub outbound: String,
}

pub fn list(template: &Value) -> Vec<Device> {
    let all = template[KEY].as_array().into_iter().flatten();
    all.filter_map(|d| Device::deserialize(d).ok()).collect()
}

/// Keeps what the user says of a device. One with nothing said is forgotten.
pub fn save(template: &mut Value, device: &Device) -> Result<()> {
    if device.key.parse::<Ipv4Addr>().is_err() && !is_mac(&device.key) {
        bail!(tr!("不认识这个设备：{}", "Unknown device: {}", device.key));
    }
    let device = Device { name: device.name.trim().to_owned(), ..device.clone() };
    let mut all = list(template);
    let is_plain = device.name.is_empty() && device.outbound.is_empty();
    match all.iter().position(|d| d.key == device.key) {
        Some(at) if is_plain => drop(all.remove(at)),
        Some(at) => all[at] = device,
        None if is_plain => {}
        None => all.push(device),
    }
    let template = template.as_object_mut().context(tr!("模板格式错误", "The template is damaged"))?;
    match all.is_empty() {
        true => drop(template.shift_remove(KEY)),
        false => drop(template.insert(KEY.into(), json!(all))),
    }
    Ok(())
}

/// Follows a subscription's new name; whether a device went to one of its nodes.
pub(crate) fn rename_subscription(template: &mut Value, old: &str, new: &str) -> bool {
    let (old, new) = (tag_prefix(old), tag_prefix(new));
    let all = template.get_mut(KEY).and_then(Value::as_array_mut).into_iter().flatten();
    all.filter_map(|device| rename_node(device, &old, &new).then_some(())).count() > 0
}

/// Puts the ways into a config that has all its outbounds, after the kernel's own steps, which find out
/// names, and before the modes. `is_shared` says whether any device can come.
pub(crate) fn open(config: &mut Value, is_shared: bool) -> Result<()> {
    let devices = list(config);
    config.as_object_mut().context(tr!("模板格式错误", "The template is damaged"))?.shift_remove(KEY);
    let known = groups::choices(config);
    let ways: Vec<Value> = devices
        .iter()
        .filter(|d| is_shared && !d.outbound.is_empty())
        .map(|d| {
            let source = if is_mac(&d.key) {
                json!({ "source_mac_address": [d.key] })
            } else {
                json!({ "source_ip_cidr": [format!("{}/32", d.key)] })
            };
            // The printer beside it is not behind any node.
            let mut rule = json!({
                "type": "logical", "mode": "and", "rules": [source, { "ip_is_private": true, "invert": true }],
            });
            // One whose way is gone gets no other, which the user did not choose.
            rules::set(&mut rule, if known.contains(&d.outbound) { &d.outbound } else { REJECT });
            rule
        })
        .collect();
    if ways.is_empty() {
        return Ok(());
    }
    config["route"]["find_neighbor"] = json!(true);
    let rules = rules_mut(config)?;
    let at = rules.iter().position(|r| target(r).is_some() && !is_added(r)).unwrap_or(rules.len());
    rules.splice(at..at, ways);
    Ok(())
}

/// Whether a rule is the way of a device.
pub(crate) fn is_way(rule: &Value) -> bool {
    let source = &rule["rules"][0];
    let is_source = source.get("source_mac_address").or(source.get("source_ip_cidr")).is_some();
    is_source && rule["rules"][1]["ip_is_private"] == true
}

fn is_mac(text: &str) -> bool {
    text.len() == 17 && text.split(':').count() == 6 && text.split(':').all(|p| u8::from_str_radix(p, 16).is_ok())
}

/// The hardware addresses of the devices this Mac has talked to lately, by their IP. macOS shows none, and
/// no error, to an app that was not allowed to reach the local network.
pub fn neighbors() -> HashMap<Ipv4Addr, String> {
    let output = Command::new("/usr/sbin/arp").args(["-a", "-n"]).output();
    output.map(|o| read(&String::from_utf8_lossy(&o.stdout))).unwrap_or_default()
}

/// Lines as `? (192.168.1.5) at 0:1b:c:d:e:f on en0 ifscope [ethernet]`.
fn read(text: &str) -> HashMap<Ipv4Addr, String> {
    let neighbor = |line: &str| {
        let mut words = line.split(' ').skip(1);
        let ip = words.next()?.trim_matches(['(', ')']).parse().ok()?;
        Some((ip, mac(words.nth(1)?)?))
    };
    text.lines().filter_map(neighbor).collect()
}

/// A hardware address with two digits in each part, which some tools leave out.
pub(crate) fn mac(text: &str) -> Option<String> {
    let parts = text.split(':').map(|p| u8::from_str_radix(p, 16)).collect::<Result<Vec<_>, _>>().ok()?;
    // All ones is everybody.
    let is_one = parts.len() == 6 && parts.iter().any(|p| *p != 0xff);
    is_one.then(|| parts.iter().map(|p| format!("{p:02x}")).collect::<Vec<_>>().join(":"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::build;

    const MAC: &str = "00:1b:0c:0d:0e:0f";

    fn device(key: &str, name: &str, outbound: &str) -> Device {
        Device { key: key.into(), name: name.into(), outbound: outbound.into() }
    }

    fn template() -> Value {
        json!({
            "inbounds": [{ "type": "mixed", "tag": "in", "listen_port": 7890 }],
            "outbounds": [{ "type": "direct", "tag": "DIRECT" }, { "type": "selector", "tag": "TV", "outbounds": ["DIRECT"] }],
            "route": { "rules": [{ "action": "sniff" }, { "clash_mode": "direct", "outbound": "DIRECT" }] },
        })
    }

    #[test]
    fn remembers_what_is_said() {
        let mut t = template();
        save(&mut t, &device(MAC, " 电视 ", "TV")).unwrap();
        save(&mut t, &device("192.168.1.9", "", "REJECT")).unwrap();
        assert_eq!(list(&t)[0], device(MAC, "电视", "TV"));
        assert!(save(&mut t, &device("tv", "", "")).is_err());
        assert!(groups::remove(&mut t, "TV").unwrap_err().to_string().contains("电视"));
        save(&mut t, &device(MAC, "", "")).unwrap();
        save(&mut t, &device("192.168.1.9", "", "")).unwrap();
        assert_eq!(t, template());
    }

    #[test]
    fn puts_the_ways_between_the_steps_and_the_modes() {
        let mut t = template();
        for d in [device(MAC, "", "TV"), device("192.168.1.9", "", "A / gone"), device("192.168.1.8", "named", "")] {
            save(&mut t, &d).unwrap();
        }
        let config = build(&t, &[], &[]).unwrap().config;
        assert_eq!((config.get(KEY), config["route"]["rules"].as_array().unwrap().len()), (None, 2));

        crate::lan::share(&mut t, crate::lan::Share::Proxy, &[Ipv4Addr::new(192, 168, 1, 5)], None);
        let config = build(&t, &[], &[]).unwrap().config;
        let rules = config["route"]["rules"].as_array().unwrap();
        assert_eq!((rules.len(), &rules[1]["action"]), (5, &json!("sniff")));
        assert_eq!((&rules[2]["rules"][0]["source_mac_address"], &rules[2]["outbound"]), (&json!([MAC]), &json!("TV")));
        assert_eq!(
            (&rules[3]["rules"][0]["source_ip_cidr"], &rules[3]["action"]),
            (&json!(["192.168.1.9/32"]), &json!("reject"))
        );
        assert!(is_added(&rules[2]) && is_added(&rules[3]) && !is_added(&rules[4]));
    }

    #[test]
    fn reads_the_systems_table() {
        let text = "? (192.168.1.5) at 0:1b:c:d:e:f on en0 ifscope [ethernet]\n\
                    ? (192.168.1.7) at (incomplete) on en0 ifscope [ethernet]\n\
                    ? (192.168.1.255) at ff:ff:ff:ff:ff:ff on en0 ifscope [ethernet]\n";
        assert_eq!(read(text), HashMap::from([(Ipv4Addr::new(192, 168, 1, 5), MAC.to_owned())]));
    }
}
