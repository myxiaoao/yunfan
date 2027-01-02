//! Merges the nodes of all enabled subscriptions into the user's own sing-box config.
//!
//! The template is a normal sing-box config whose groups may also have a `nodes` key:
//!
//! ```json
//! { "type": "selector", "tag": "HK", "outbounds": ["DIRECT"],
//!   "nodes": { "filter": "(?i)hk", "subscriptions": ["Airport"] } }
//! ```
//!
//! Both fields are optional: `{}` takes every node. `countries` takes those that were found to come out
//! in one of them, and `services` those from where all of these take visitors.

use crate::chain;
use crate::delay::{self, TestEntry};
use crate::devices;
use crate::groups;
use crate::lan;
use crate::names;
use crate::networks;
use crate::parse::Node;
use crate::ports;
use crate::rule_groups;
use crate::rule_sets;
use crate::rules;
use crate::subscription::Subscription;
use crate::tailscale;
use crate::tr;
use anyhow::{Context, Result, bail};
use fancy_regex::Regex;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::net::IpAddr;

/// Where the kernel listens: for this computer only.
pub(crate) const LOCAL: &str = "127.0.0.1";
/// What a group without members holds, so its traffic is refused rather than sent directly.
pub(crate) const EMPTY_GROUP: &str = "NO-NODE";
/// The key of a node that is reached through ShadowTLS: its version, password and TLS. To the kernel that is
/// another outbound, which would be a node of its own if it stood among them.
pub(crate) const SHADOW_TLS: &str = "shadow_tls";

#[derive(Debug, Clone, PartialEq)]
pub struct Skipped {
    pub tag: String,
    pub reason: String,
}

pub struct Built {
    pub config: Value,
    /// Tags of the nodes, which are the first outbounds of the config in this order.
    pub nodes: Vec<String>,
    /// Where the connections to the relays of Tailscale go, when that is not the direct way.
    pub relay: Option<String>,
}

#[derive(Deserialize)]
struct Selection {
    filter: Option<String>,
    subscriptions: Option<Vec<String>>,
    /// The tags of the nodes that come out where the user wants, from [`groups::place`].
    ///
    /// [`groups::place`]: crate::groups::place
    placed: Option<Vec<String>>,
}

struct Entry<'a> {
    tag: String,
    name: &'a str,
    subscription: &'a str,
    outbound: Value,
}

/// `skipped` holds nodes the kernel refused in an earlier attempt.
pub fn build(template: &Value, subscriptions: &[Subscription], skipped: &[Skipped]) -> Result<Built> {
    let entries = entries(subscriptions, skipped);
    let mut config = template.clone();
    groups::lock(&mut config)?;
    rule_groups::strip(&mut config);
    networks::strip(&mut config);
    rule_sets::strip(&mut config);
    let mut outbounds: Vec<Value> = entries.iter().map(|e| e.outbound.clone()).collect();
    let mut hulls: Vec<Value> = outbounds.iter_mut().filter_map(take_hull).collect();
    outbounds.iter_mut().chain(&mut hulls).for_each(keep_alive);
    let mut needs_block = false;

    let own =
        config["outbounds"].as_array().context(tr!("模板缺少 outbounds", "The template has no outbounds"))?.clone();
    for mut group in own {
        groups::strip(&mut group);
        if let Some(selection) = group.as_object_mut().and_then(|g| g.shift_remove("nodes")) {
            let tag = group["tag"].as_str().unwrap_or_default().to_owned();
            let mut members = group["outbounds"].as_array().cloned().unwrap_or_default();
            let mut nodes = select(&selection, &entries).with_context(|| tr!("策略组 {tag}", "Policy group {tag}"))?;
            // The kernel starts with the first member, from [`groups::start_with`], and so with another node when
            // that one is gone.
            if let Some(first) = selection["first"].as_str() {
                nodes.sort_by_key(|node| node != first);
                nodes.append(&mut members);
            }
            members.append(&mut nodes);
            group["outbounds"] = Value::Array(members);
        }
        if let Some(members) = group.get_mut("outbounds").and_then(Value::as_array_mut).filter(|m| m.is_empty()) {
            needs_block = true;
            members.push(json!(EMPTY_GROUP));
        }
        outbounds.push(group);
    }
    if entries.is_empty() {
        leave_empty_out(&mut outbounds);
    }
    if needs_block {
        outbounds.push(json!({ "type": "block", "tag": EMPTY_GROUP }));
    }
    outbounds.extend(hulls);
    config["outbounds"] = Value::Array(outbounds);
    let relay = tailscale::take_relay(&mut config);
    // Before the names of the user, which count more.
    let has_tailnet = tailscale::open(&mut config);
    if has_tailnet && config["outbounds"].as_array().into_iter().flatten().any(|o| o["tag"] == tailscale::TAG) {
        bail!(tr!(
            "先给策略组「{}」换个名称，Tailscale 要用这个名称",
            "Rename the policy group “{}” first: Tailscale needs this name",
            tailscale::TAG
        ));
    }
    names::open(&mut config)?;
    refuse_ipv6(&mut config);
    // It has IPv6 too. The ports with a way of their own come first, as they lead nowhere else.
    let (of_tailnet, of_lan): (Vec<_>, Vec<_>) =
        devices::take(&mut config)?.into_iter().partition(|d| tailscale::is_of_tailnet(&d.key));
    let locked = groups::locked(template);
    if has_tailnet {
        if tailscale::is_exit(&config) {
            devices::open(&mut config, &of_tailnet, &locked)?;
        }
        tailscale::lead(&mut config)?;
    }
    ports::open(&mut config)?;
    let guests = lan::open(&mut config)?;
    if guests.is_some() {
        devices::open(&mut config, &of_lan, &locked)?;
    }
    if let Some(guests) = &guests {
        lan::keep_out(&mut config, guests, &lan::itself())?;
        if has_tailnet {
            tailscale::keep_out(&mut config, guests);
        }
    }
    if has_tailnet {
        tailscale::lead_names(&mut config, &names::steps(template), guests.as_ref());
    }
    // The kernel's own check does not see this, and it would end over it.
    if let Some(name) = rule_sets::missing(&config) {
        bail!(tr!(
            "有规则在使用「{name}」，但没有这个规则集。先重新添加它，或删除这条规则",
            "A rule uses “{name}”, but there is no such rule set. Add it again, or delete the rule"
        ));
    }
    name_downloads(&mut config);
    Ok(Built { config, nodes: entries.into_iter().map(|e| e.tag).collect(), relay: relay.filter(|_| has_tailnet) })
}

/// The outbound that the ShadowTLS of a node takes, which it then goes through.
fn take_hull(node: &mut Value) -> Option<Value> {
    let mut hull = node.as_object_mut()?.shift_remove(SHADOW_TLS)?;
    let tag = format!("shadow-tls: {}", node["tag"].as_str()?);
    let fields = [("type", json!("shadowtls")), ("tag", json!(tag))];
    let fields = fields.into_iter().chain(["server", "server_port"].map(|key| (key, node[key].clone())));
    for (key, value) in fields.chain(node.get("detour").map(|entry| ("detour", entry.clone()))) {
        hull[key] = value;
    }
    node["detour"] = json!(tag);
    Some(hull)
}

/// Routers and firewalls on the way forget a connection that was silent for some minutes, and tell nobody. The kernel
/// says nothing for five by itself, and then gives what a program asks next to a connection that is dead.
fn keep_alive(node: &mut Value) {
    // One behind another makes no connection of its own.
    if node.get("detour").is_none() {
        (node["tcp_keep_alive"], node["tcp_keep_alive_interval"]) = (json!("30s"), json!("15s"));
    }
}

/// The node that `outbound` belongs to: itself, or the one that goes through it.
pub(crate) fn node_at(config: &Value, nodes: usize, outbound: usize) -> Option<usize> {
    let all = config["outbounds"].as_array()?;
    let is_hull = all.get(outbound)?["type"] == "shadowtls";
    let through = || all[..nodes].iter().position(|o| is_hull && o["detour"] == all[outbound]["tag"]);
    if outbound < nodes { Some(outbound) } else { through() }
}

/// Without any node there is nothing to go through. A group then does without the members that lead
/// nowhere, when it has others, as the direct way: the whole computer would be offline until the first
/// subscription. The kernel remembers what the user chose, so that is back with the nodes.
fn leave_empty_out(outbounds: &mut [Value]) {
    let mut empty = vec![json!(EMPTY_GROUP)];
    // A group of empty ones is empty too.
    loop {
        let is_empty = |o: &&Value| {
            let members = o["outbounds"].as_array();
            !empty.contains(&o["tag"]) && members.is_some_and(|all| all.iter().all(|m| empty.contains(m)))
        };
        let more: Vec<Value> = outbounds.iter().filter(is_empty).map(|o| o["tag"].clone()).collect();
        if more.is_empty() {
            break;
        }
        empty.extend(more);
    }
    for group in outbounds.iter_mut().filter(|o| !empty.contains(&o["tag"])).filter_map(Value::as_object_mut) {
        if let Some(members) = group.get_mut("outbounds").and_then(Value::as_array_mut) {
            members.retain(|m| !empty.contains(m));
        }
        // The kernel does not start with one that names no member.
        if group.get("default").is_some_and(|d| empty.contains(d)) {
            group.shift_remove("default");
        }
    }
}

/// The address a TUN has when it takes IPv6 only to refuse it.
const TUN_IPV6: &str = "fdfe:dcba:9876::1/126";

/// Has the TUN take IPv6 too, for [`build`] to refuse it. Programs would go around the kernel there; they
/// use IPv4 at once when they are refused.
pub fn block_ipv6(template: &mut Value) {
    for tun in template["inbounds"].as_array_mut().into_iter().flatten().filter(|i| i["type"] == "tun") {
        match tun["address"].as_array_mut() {
            // Whoever gave it such an address wants IPv6.
            Some(all) if all.iter().any(|a| a.as_str().is_some_and(|a| a.contains(':'))) => {}
            Some(all) => all.push(json!(TUN_IPV6)),
            None => {}
        }
    }
}

/// Before all other rules, as sniffing would answer the program first, which then does not try IPv4.
fn refuse_ipv6(config: &mut Value) {
    let inbounds = config["inbounds"].as_array().into_iter().flatten();
    let is_blocked = |i: &&Value| i["address"].as_array().is_some_and(|all| all.iter().any(|a| a == TUN_IPV6));
    let tuns: Vec<Value> = inbounds.filter(is_blocked).map(|i| i["tag"].clone()).collect();
    if tuns.is_empty() {
        return;
    }
    // Names are asked for over IPv6 too, and get their answer from the kernel.
    let is_dns = json!({ "port": [53], "invert": true });
    let taken = json!({ "inbound": tuns, "ip_version": 6 });
    let outbounds = config["outbounds"].as_array().into_iter().flatten();
    let direct = outbounds.filter(|o| o["type"] == "direct").map(|o| o["tag"].clone()).next();
    // The local network goes on as without a TUN.
    let private = direct.map(|tag| {
        json!({
            "type": "logical", "mode": "and", "action": "route", "outbound": tag,
            "rules": [taken, is_dns, { "ip_is_private": true }],
        })
    });
    // After many refusals the kernel would drop the rest without a word, and programs wait for long.
    let public = json!({
        "type": "logical", "mode": "and", "action": "reject", "no_drop": true, "rules": [taken, is_dns],
    });
    put_first(config, private.into_iter().chain([public]).collect());
}

fn is_ipv6_rule(rule: &Value) -> bool {
    rule["type"] == "logical" && rule["rules"][0]["ip_version"] == 6 && rule["rules"][0].get("inbound").is_some()
}

/// A rule of [`refuse_ipv6`] in words.
pub(crate) fn describe(rule: &Value) -> Option<String> {
    let is_refused = rule["action"] == "reject";
    is_ipv6_rule(rule)
        .then(|| if is_refused { tr!("拦截 IPv6", "Block IPv6") } else { tr!("局域网 IPv6", "Local IPv6") })
}

/// The server that asks the router, for names of the local network.
const LAN_DNS: &str = "lan-dns";

/// Has the `router` asked for names only it knows, as the system does when its DNS server is not changed.
pub fn ask_router(template: &mut Value, router: IpAddr) {
    let Some(dns) = template["dns"].as_object_mut() else { return };
    let mut put = |key: &str, first: Value| {
        if let Some(all) = dns.entry(key).or_insert_with(|| json!([])).as_array_mut() {
            all.insert(if key == "rules" { 0 } else { all.len() }, first);
        }
    };
    put("servers", json!({ "type": "udp", "tag": LAN_DNS, "server": router }));
    put("rules", json!({ "domain_suffix": ["lan", "home.arpa"], "server": LAN_DNS }));
}

/// Takes out what only a TUN needs: its inbound, and the fake addresses, which mean nothing to
/// programs that connect without it.
pub fn remove_tun(config: &mut Value) {
    if let Some(inbounds) = config["inbounds"].as_array_mut() {
        inbounds.retain(|i| i["type"] != "tun");
    }
    let servers = config["dns"]["servers"].as_array().cloned().unwrap_or_default();
    let is_fake = |tag: &Value| servers.iter().any(|s| s["type"] == "fakeip" && s["tag"] == *tag);
    if let Some(rules) = config["dns"]["rules"].as_array_mut() {
        rules.retain(|r| !is_fake(&r["server"]));
    }
}

/// Whether the kernel with this config has a way of its own to the relays of Tailscale. It has to be told of it as it
/// starts.
pub fn has_relay_way(config: &[u8]) -> bool {
    let config: Value = serde_json::from_slice(config).unwrap_or_default();
    let mut inbounds = config["inbounds"].as_array().into_iter().flatten();
    let users = inbounds.find(|i| i["tag"] == TEST_INBOUND).and_then(|i| i["users"].as_array());
    users.is_some_and(|all| all.iter().any(|u| u["username"] == delay::RELAY))
}

pub(crate) const TEST_INBOUND: &str = "delay-test";

/// Lets delay tests reach every node of `built` by its user name, after them the direct way, and
/// downloads the way the template has for them, before any rule of the user's.
pub fn add_delay_test(built: &mut Built, entry: &TestEntry) {
    if built.nodes.is_empty() {
        return;
    }
    let outbounds = built.config["outbounds"].as_array().into_iter().flatten();
    let direct = outbounds.filter(|o| o["type"] == "direct").find_map(|o| o["tag"].as_str().map(str::to_owned));
    let tags: Vec<String> = built.nodes.iter().cloned().chain(direct).collect();
    let ways = tags.into_iter().enumerate().map(|(i, tag)| (delay::user(i), tag));
    let ways = ways.chain(download_way(&built.config).map(|tag| (delay::DOWNLOAD.into(), tag)));
    let ways: Vec<_> = ways.chain(built.relay.clone().map(|tag| (delay::RELAY.into(), tag))).collect();
    let users: Vec<Value> =
        ways.iter().map(|(user, _)| json!({ "username": user, "password": entry.password })).collect();
    let rules: Vec<Value> = ways
        .iter()
        .map(
            |(user, tag)| json!({ "inbound": [TEST_INBOUND], "auth_user": [user], "action": "route", "outbound": tag }),
        )
        .collect();
    let config = &mut built.config;
    let mut inbounds = config["inbounds"].as_array().cloned().unwrap_or_default();
    inbounds.push(json!({
        "type": "http", "tag": TEST_INBOUND, "listen": LOCAL, "listen_port": entry.port, "users": users,
    }));
    config["inbounds"] = Value::Array(inbounds);
    put_first(config, rules);
}

/// A connection to a DNS server through a node can die without a word, and the kernel only makes another once a
/// question on it has timed out. Until then all sites wait whose rule needs their address.
pub(crate) fn hurry_dns(template: &mut Value) {
    let Some(dns) = template["dns"].as_object_mut() else { return };
    // Long enough for a new connection through a slow node.
    dns.entry("timeout").or_insert_with(|| json!("5s"));
    // What is known already is used at once, and asked for again meanwhile. Not for longer, as some addresses change.
    // The kernel refuses it together with these.
    if ["disable_cache", "disable_expire"].iter().all(|key| dns.get(*key).is_none_or(|v| v == false)) {
        dns.entry("optimistic").or_insert_with(|| json!({ "enabled": true, "timeout": "1d" }));
    }
}

/// Puts rules before all others, also those of the modes.
pub(crate) fn put_first(config: &mut Value, mut rules: Vec<Value>) {
    rules.extend(config["route"]["rules"].as_array().cloned().unwrap_or_default());
    config["route"]["rules"] = Value::Array(rules);
}

/// Whether the app added a rule, for one of its own inbounds or a device: it is none of the user's rules.
pub fn is_added(rule: &Value) -> bool {
    let inbound = rule["inbound"][0].as_str().or(rule["rules"][0]["inbound"][0].as_str()).unwrap_or_default();
    inbound == TEST_INBOUND
        || inbound.starts_with(ports::MARK)
        || inbound.starts_with(lan::MARK)
        || devices::is_way(rule)
        || tailscale::is_way(rule)
        || is_ipv6_rule(rule)
}

/// Whether a rule is for a port of this Mac that no other device can reach.
pub(crate) fn is_own_port(rule: &Value) -> bool {
    let inbound = rule["inbound"][0].as_str().unwrap_or_default();
    inbound == TEST_INBOUND || inbound.starts_with(ports::MARK)
}

/// What the kernel downloads rule sets with.
const DOWNLOADS: &str = "rule-sets";

/// Says what the kernel downloads rule sets through. From 1.15 on it does not start when it has to choose by itself.
fn name_downloads(config: &mut Value) {
    let is_remote = |set: &Value| set["type"] == "remote";
    let has_remote = config["route"]["rule_set"].as_array().into_iter().flatten().any(is_remote);
    // Of several of the user the kernel takes the first one.
    if !has_remote || config["http_clients"].as_array().is_some_and(|all| !all.is_empty()) {
        return;
    }
    let way = rules::main_way(config);
    let mut outbounds = config["outbounds"].as_array().into_iter().flatten();
    // It refuses to go through one that does nothing.
    let is_direct = outbounds.any(|o| o["type"] == "direct" && o["tag"].as_str() == way.as_deref());
    let mut client = json!({ "tag": DOWNLOADS });
    if let Some(way) = way.filter(|_| !is_direct) {
        client["detour"] = json!(way);
    }
    config["http_clients"] = json!([client]);
    config["route"]["default_http_client"] = json!(DOWNLOADS);
}

/// Where the kernel would download rule sets through.
fn download_way(config: &Value) -> Option<String> {
    let client = &config["route"]["default_http_client"];
    let clients = config["http_clients"].as_array().into_iter().flatten();
    let detour = clients.filter(|c| client.is_string() && c["tag"] == *client).find_map(|c| c["detour"].as_str());
    detour.map(str::to_owned).or_else(|| rules::main_way(config))
}

/// The names of the nodes a group with this `nodes` key would hold.
pub(crate) fn matching(subscriptions: &[Subscription], selection: &Value) -> Result<Vec<String>> {
    let tags = select(selection, &entries(subscriptions, &[]))?;
    Ok(tags.iter().filter_map(|t| t.as_str().map(str::to_owned)).collect())
}

/// What the tags of a subscription's nodes begin with.
pub fn tag_prefix(subscription: &str) -> String {
    format!("{subscription} / ")
}

/// Tags always carry the subscription's name: adding another subscription then never renames a
/// node, and the kernel keeps the user's selections, which it remembers by tag.
/// The tag of a node of `subscription` that has this name. `used` has those before it: some subscriptions give
/// several nodes one name.
fn tag_of(subscription: &str, name: &str, used: &mut HashSet<String>) -> String {
    let base = format!("{}{name}", tag_prefix(subscription));
    let numbered = (2..).map(|n| format!("{base} #{n}"));
    let tag = std::iter::once(base.clone()).chain(numbered).find(|tag| !used.contains(tag)).unwrap_or_default();
    used.insert(tag.clone());
    tag
}

/// The tags of a subscription's nodes, in their order; `None` for those that cannot be used.
pub fn tags(subscription: &Subscription) -> Vec<Option<String>> {
    let mut used = HashSet::new();
    let tag = |n: &Node| n.outbound.is_ok().then(|| tag_of(&subscription.name, &n.name, &mut used));
    subscription.nodes.iter().map(tag).collect()
}

fn entries<'a>(subscriptions: &'a [Subscription], skipped: &[Skipped]) -> Vec<Entry<'a>> {
    let mut used = HashSet::new();
    let mut entries = vec![];
    for sub in subscriptions.iter().filter(|s| s.enabled) {
        for node in &sub.nodes {
            let Ok(outbound) = &node.outbound else { continue };
            let tag = tag_of(&sub.name, &node.name, &mut used);
            if skipped.iter().any(|s| s.tag == tag) || sub.hides(&tag) {
                continue;
            }
            let outbound = json_with_tag(with_entry(outbound, &sub.name), &tag);
            entries.push(Entry { tag, name: &node.name, subscription: &sub.name, outbound });
        }
    }
    let nodes: HashMap<String, Value> = entries.iter().map(|e| (e.tag.clone(), e.outbound.clone())).collect();
    entries.retain_mut(|e| match chain::resolve(&nodes, &e.outbound) {
        Some(linked) => linked.map(|outbound| e.outbound = json_with_tag(outbound, &e.tag)).is_ok(),
        None => true,
    });
    entries
}

/// The outbound of a node, which may name another of its subscription, with the tag of that.
fn with_entry(outbound: &Value, subscription: &str) -> Value {
    let mut outbound = outbound.clone();
    if let Some(entry) = chain::own_entry(&outbound, subscription) {
        outbound["detour"] = json!(entry);
    }
    outbound
}

fn json_with_tag(mut outbound: Value, tag: &str) -> Value {
    outbound["tag"] = json!(tag);
    outbound
}

/// The usable nodes by their tags.
pub(crate) fn nodes(subscriptions: &[Subscription]) -> HashMap<String, Value> {
    entries(subscriptions, &[]).into_iter().map(|e| (e.tag, e.outbound)).collect()
}

/// Why chains cannot be used now, by their tags.
pub fn broken_chains(subscriptions: &[Subscription], skipped: &[Skipped]) -> Vec<Skipped> {
    let nodes: HashMap<String, Value> =
        entries(subscriptions, skipped).into_iter().map(|e| (e.tag, e.outbound)).collect();
    let mut broken = vec![];
    for sub in subscriptions {
        for (node, tag) in sub.nodes.iter().zip(tags(sub)) {
            if let (Ok(outbound), Some(tag)) = (&node.outbound, tag)
                && let Some(Err(reason)) = chain::resolve(&nodes, &with_entry(outbound, &sub.name))
            {
                broken.push(Skipped { tag, reason });
            }
        }
    }
    broken
}

fn select(selection: &Value, entries: &[Entry]) -> Result<Vec<Value>> {
    let selection = Selection::deserialize(selection)?;
    let filter = selection.filter.as_deref().map(Regex::new).transpose()?;
    let mut tags = vec![];
    for e in entries {
        let wanted = selection.subscriptions.as_ref().is_none_or(|s| s.iter().any(|n| n == e.subscription));
        let placed = selection.placed.as_ref().is_none_or(|p| p.contains(&e.tag));
        let matches = match &filter {
            Some(f) => f.is_match(e.name)?,
            None => true,
        };
        if wanted && placed && matches {
            tags.push(json!(e.tag));
        }
    }
    Ok(tags)
}
