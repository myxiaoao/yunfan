//! Other devices of the network with a way of their own: all that one sends goes through one group or
//! node, or nowhere, whatever the rules and the mode say. The template keeps them under a key of the
//! app's own.

use crate::config::{is_added, tag_prefix};
use crate::groups;
use crate::ports::rename_node;
use crate::rules::{self, REJECT, mode_of, rules, rules_mut, target};
use crate::tailscale::is_of_tailnet;
use crate::tr;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr};
use std::process::Command;

const KEY: &str = "devices";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Device {
    /// Its hardware address, which stays when the network gives it another IP, or its IP when that one
    /// is not known.
    pub key: String,
    /// Its other addresses, for one of the Tailscale network: it can come with any of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<String>,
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
    if device.key.parse::<Ipv4Addr>().is_err() && !is_mac(&device.key) && !is_of_tailnet(&device.key) {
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
    store(template, &all)
}

/// Forgets those of the Tailscale network: in another one their addresses are of others.
pub fn forget_tailnet(template: &mut Value) -> Result<()> {
    let mut all = list(template);
    all.retain(|d| !is_of_tailnet(&d.key));
    store(template, &all)
}

fn store(template: &mut Value, all: &[Device]) -> Result<()> {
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

/// Takes them out of a config, which the kernel would refuse with them.
pub(crate) fn take(config: &mut Value) -> Result<Vec<Device>> {
    let devices = list(config);
    config.as_object_mut().context(tr!("模板格式错误", "The template is damaged"))?.shift_remove(KEY);
    Ok(devices)
}

/// Puts the ways of these into a config that has all its outbounds, after the kernel's own steps, which find out
/// names, and before the modes. What the rules refuse stays refused for a device, and what they send to a `locked`
/// group goes there.
pub(crate) fn open(config: &mut Value, devices: &[Device], locked: &[String]) -> Result<()> {
    let known = groups::choices(config);
    let kept = kept_rules(rules(config), locked);
    let mut ways: Vec<Value> = vec![];
    for device in devices.iter().filter(|d| !d.outbound.is_empty()) {
        let source = if is_mac(&device.key) {
            json!({ "source_mac_address": [device.key] })
        } else {
            let addresses = [&device.key].into_iter().chain(&device.also).filter_map(|a| a.parse::<IpAddr>().ok());
            let network = |a: IpAddr| format!("{a}/{}", if a.is_ipv4() { 32 } else { 128 });
            json!({ "source_ip_cidr": addresses.map(network).collect::<Vec<_>>() })
        };
        // The printer beside it is not behind any node.
        let from = [source, json!({ "ip_is_private": true, "invert": true })];
        let way = |rest: Option<&Value>| {
            let conditions: Vec<&Value> = from.iter().chain(rest).collect();
            json!({ "type": "logical", "mode": "and", "rules": conditions })
        };
        // One whose way is gone gets no other, which the user did not choose.
        let outbound = if known.contains(&device.outbound) { device.outbound.as_str() } else { REJECT };
        for rule in kept.iter().filter(|_| outbound != REJECT) {
            let mut own = way(rule.condition.as_ref());
            match &rule.action {
                Some(action) => own.as_object_mut().into_iter().for_each(|o| o.extend(action.clone())),
                None => rules::set(&mut own, outbound),
            }
            ways.push(own);
        }
        let mut last = way(None);
        rules::set(&mut last, outbound);
        ways.push(last);
    }
    if ways.is_empty() {
        return Ok(());
    }
    if devices.iter().any(|d| is_mac(&d.key)) {
        config["route"]["find_neighbor"] = json!(true);
    }
    let rules = rules_mut(config)?;
    let at = rules.iter().position(|r| target(r).is_some() && !is_added(r)).unwrap_or(rules.len());
    rules.splice(at..at, ways);
    Ok(())
}

/// A rule as a device with a way of its own meets it.
struct Kept {
    /// `None` for a step that is taken with everything.
    condition: Option<Value>,
    /// What stays of it; `None` for one whose traffic goes the way of the device.
    action: Option<Map<String, Value>>,
}

/// The rules up to the last that counts for such a device too. Those between them stay in their places, as
/// one may take out what a later one refuses.
fn kept_rules(rules: &[Value], locked: &[String]) -> Vec<Kept> {
    let counts = |rule: &Value| target(rule).is_some_and(|t| t == REJECT || locked.contains(&t));
    let is_step = |rule: &Value| rule["action"] == "resolve";
    let own = rules.iter().filter(|r| !is_added(r) && mode_of(r).is_none());
    let mut kept: Vec<Kept> = vec![];
    let mut end = 0;
    for rule in own.filter(|r| target(r).is_some() || is_step(r)) {
        let (mut condition, mut action) = (Map::new(), Map::new());
        for (key, value) in rule.as_object().into_iter().flatten() {
            let is_action = ["action", "outbound", "method", "no_drop"].contains(&key.as_str())
                || (is_step(rule) && ["server", "strategy", "disable_cache", "rewrite_ttl"].contains(&key.as_str()));
            if is_action { &mut action } else { &mut condition }.insert(key.clone(), value.clone());
        }
        kept.push(Kept {
            condition: (!condition.is_empty()).then_some(Value::Object(condition)),
            action: (counts(rule) || is_step(rule)).then_some(action),
        });
        if counts(rule) {
            end = kept.len();
        }
    }
    kept.truncate(end);
    kept
}

/// What a rule of a device matches besides the device: one of the user's rules that counts for it too.
pub fn own_condition(rule: &Value) -> Option<&Value> {
    rule["rules"].get(2).filter(|_| is_way(rule))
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
        Device { key: key.into(), name: name.into(), outbound: outbound.into(), ..Device::default() }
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
        assert!(
            save(&mut t, &device("tv", "", "")).is_err() && save(&mut t, &device("2001:db8::1", "", "TV")).is_err()
        );
        // One of the Tailscale network can have an address of IPv6 alone.
        save(&mut t, &device("fd7a:115c:a1e0::3", "", "TV")).unwrap();
        assert_eq!(list(&t).len(), 3);
        forget_tailnet(&mut t).unwrap();
        assert_eq!(list(&t).len(), 2);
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
        // What keeps the devices out of this Mac is around them.
        let rules = &config["route"]["rules"].as_array().unwrap()[1..];
        assert_eq!((rules.len(), &rules[1]["action"]), (7, &json!("sniff")));
        assert_eq!((&rules[2]["rules"][0]["source_mac_address"], &rules[2]["outbound"]), (&json!([MAC]), &json!("TV")));
        assert_eq!(
            (&rules[3]["rules"][0]["source_ip_cidr"], &rules[3]["action"]),
            (&json!(["192.168.1.9/32"]), &json!("reject"))
        );
        assert!(rules[2..6].iter().all(is_added) && !is_added(&rules[6]));
    }

    #[test]
    fn keeps_what_is_refused_and_locked() {
        let mut t = template();
        t["outbounds"]
            .as_array_mut()
            .unwrap()
            .push(json!({ "type": "selector", "tag": "AI", "outbounds": ["DIRECT"], "locked": true }));
        let own = json!([
            { "domain": ["ok.ads.example"], "outbound": "TV" },
            { "action": "resolve", "server": "x" },
            { "domain_suffix": ["ads.example"], "action": "reject" },
            { "domain": ["ai.example"], "action": "route", "outbound": "AI" },
            { "domain": ["last.example"], "outbound": "TV" },
        ]);
        t["route"]["rules"].as_array_mut().unwrap().extend(own.as_array().unwrap().clone());
        save(&mut t, &device(MAC, "", "DIRECT")).unwrap();
        save(&mut t, &device("192.168.1.9", "", "REJECT")).unwrap();
        crate::lan::share(&mut t, crate::lan::Share::Proxy, &[Ipv4Addr::new(192, 168, 1, 5)], None);
        let config = build(&t, &[], &[]).unwrap().config;
        let added: Vec<Value> =
            config["route"]["rules"].as_array().unwrap().iter().filter(|r| is_way(r)).cloned().collect();
        let to = |rule: &Value| target(rule).unwrap_or_else(|| rule["action"].to_string());
        // One that takes out what the next refuses goes the way of the device, before that.
        assert_eq!(
            added.iter().map(to).collect::<Vec<_>>(),
            ["DIRECT", "\"resolve\"", "REJECT", "AI", "DIRECT", "REJECT"]
        );
        assert_eq!(own_condition(&added[2]), Some(&json!({ "domain_suffix": ["ads.example"] })));
        assert_eq!((own_condition(&added[1]), &added[1]["server"]), (None, &json!("x")));
        assert!(own_condition(&added[4]).is_none() && added.iter().all(is_added));
    }

    #[test]
    fn reads_the_systems_table() {
        let text = "? (192.168.1.5) at 0:1b:c:d:e:f on en0 ifscope [ethernet]\n\
                    ? (192.168.1.7) at (incomplete) on en0 ifscope [ethernet]\n\
                    ? (192.168.1.255) at ff:ff:ff:ff:ff:ff on en0 ifscope [ethernet]\n";
        assert_eq!(read(text), HashMap::from([(Ipv4Addr::new(192, 168, 1, 5), MAC.to_owned())]));
    }
}
