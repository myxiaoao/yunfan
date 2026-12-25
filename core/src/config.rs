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
//! in one of them.

use crate::delay::{self, TestEntry};
use crate::devices;
use crate::groups;
use crate::lan;
use crate::networks;
use crate::ports;
use crate::rule_groups;
use crate::rule_sets;
use crate::rules;
use crate::subscription::Subscription;
use anyhow::{Context, Result};
use fancy_regex::Regex;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashSet;

/// Where the kernel listens: for this computer only.
pub(crate) const LOCAL: &str = "127.0.0.1";
/// What a group without members holds, so its traffic is refused rather than sent directly.
pub(crate) const EMPTY_GROUP: &str = "NO-NODE";

#[derive(Debug, Clone, PartialEq)]
pub struct Skipped {
    pub tag: String,
    pub reason: String,
}

pub struct Built {
    pub config: Value,
    /// Tags of the nodes, which are the first outbounds of the config in this order.
    pub nodes: Vec<String>,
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
    rule_groups::strip(&mut config);
    networks::strip(&mut config);
    rule_sets::strip(&mut config);
    let mut outbounds: Vec<Value> = entries.iter().map(|e| e.outbound.clone()).collect();
    let mut needs_block = false;

    let own = config["outbounds"].as_array().context("模板缺少 outbounds")?.clone();
    for mut group in own {
        groups::strip(&mut group);
        if let Some(selection) = group.as_object_mut().and_then(|g| g.shift_remove("nodes")) {
            let tag = group["tag"].as_str().unwrap_or_default().to_owned();
            let mut members = group["outbounds"].as_array().cloned().unwrap_or_default();
            members.extend(select(&selection, &entries).with_context(|| format!("策略组 {tag}"))?);
            if members.is_empty() {
                needs_block = true;
                members.push(json!(EMPTY_GROUP));
            }
            group["outbounds"] = Value::Array(members);
        }
        outbounds.push(group);
    }
    if entries.is_empty() {
        leave_empty_out(&mut outbounds);
    }
    if needs_block {
        outbounds.push(json!({ "type": "block", "tag": EMPTY_GROUP }));
    }
    config["outbounds"] = Value::Array(outbounds);
    ports::open(&mut config)?;
    let is_shared = lan::open(&mut config)?;
    devices::open(&mut config, is_shared)?;
    Ok(Built { config, nodes: entries.into_iter().map(|e| e.tag).collect() })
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
    let ways: Vec<_> = ways.chain(download_way(&built.config).map(|tag| (delay::DOWNLOAD.into(), tag))).collect();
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
fn entries<'a>(subscriptions: &'a [Subscription], skipped: &[Skipped]) -> Vec<Entry<'a>> {
    let mut used = HashSet::new();
    let mut entries = vec![];
    for sub in subscriptions.iter().filter(|s| s.enabled) {
        for node in &sub.nodes {
            let Ok(outbound) = &node.outbound else { continue };
            let base = format!("{}{}", tag_prefix(&sub.name), node.name);
            let mut tag = base.clone();
            let mut n = 2;
            while !used.insert(tag.clone()) {
                tag = format!("{base} #{n}");
                n += 1;
            }
            if skipped.iter().any(|s| s.tag == tag) {
                continue;
            }
            let mut outbound = outbound.clone();
            outbound["tag"] = json!(tag);
            entries.push(Entry { tag, name: &node.name, subscription: &sub.name, outbound });
        }
    }
    entries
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
