//! The config of Surge, and its modules.

use super::rule::{Reader, fields, unquote};
use super::{Draft, Group, Rule};
use crate::chain;
use crate::groups::Choice;
use crate::parse;
use crate::tr;
use serde_json::json;
use std::collections::{BTreeMap, HashMap};

const DIRECT: &str = "DIRECT";
/// What only works by reading what HTTPS hides, or runs programs.
const NEVER: [&str; 7] = ["mitm", "script", "url rewrite", "header rewrite", "body rewrite", "map local", "panel"];

/// Whether a line is the title of a section.
pub fn is_surge(text: &str) -> bool {
    text.lines().any(|l| section(l).is_some_and(|s| ["general", "proxy", "proxy group", "rule"].contains(&s.as_str())))
        || text.lines().any(|l| l.starts_with("#!name"))
}

fn section(line: &str) -> Option<String> {
    Some(line.trim().strip_prefix('[')?.strip_suffix(']')?.trim().to_lowercase())
}

pub fn read(text: &str) -> Draft {
    let (mut draft, mut reader) = (Draft::default(), Reader::default());
    let mut at = String::new();
    let mut left_out: BTreeMap<String, usize> = BTreeMap::new();
    for line in text.lines().map(str::trim) {
        if let Some(about) = line.strip_prefix("#!") {
            // A whole config can start with where it is kept up to date.
            draft.is_module |= ["name", "desc"].iter().any(|key| about.starts_with(key));
            draft.name = draft
                .name
                .or(about.strip_prefix("name").and_then(|n| n.trim().strip_prefix('=')).map(|n| n.trim().to_owned()));
            continue;
        }
        if let Some(section) = section(line) {
            at = section;
            continue;
        }
        let line = without_comment(line);
        if line.is_empty() {
            continue;
        }
        match at.as_str() {
            "rule" => match reader.rule(line) {
                Ok((condition, policy)) => draft.rules.push(Rule { condition, policy }),
                Err(why) => draft.skip(line, why),
            },
            "proxy" | "proxy group" => {
                let Some((name, value)) = line.split_once('=') else { continue };
                let name = unquote(name).to_owned();
                if at == "proxy" { proxy(name, value, &mut draft) } else { group(name, value, &mut draft) }
            }
            section => *left_out.entry(section.to_owned()).or_default() += 1,
        }
    }
    chain::join(&mut draft.nodes);
    for (section, count) in left_out {
        let why = if NEVER.contains(&section.as_str()) {
            tr!("需要解密 HTTPS 或运行脚本，云帆不做", "needs HTTPS decryption or scripts, which Yunfan does not do")
        } else {
            tr!("保持云帆现在的设置", "Yunfan keeps its own settings")
        };
        draft.skip(tr!("[{section}] 的 {count} 行", "{count} lines of [{section}]"), why);
    }
    (draft.sets, draft.rest) = (reader.sets, reader.rest);
    draft
}

/// A comment begins a line or follows a space, as addresses have `//` and `#` too.
fn without_comment(line: &str) -> &str {
    if line.starts_with(['#', ';']) || line.starts_with("//") {
        return "";
    }
    let ends = [" #", " //", " ;"].iter().filter_map(|mark| line.find(mark));
    line[..ends.min().unwrap_or(line.len())].trim()
}

/// `name = trojan, server, 443, password=…`
fn proxy(name: String, value: &str, draft: &mut Draft) {
    let fields = fields(value);
    let kind = fields[0].to_lowercase();
    match kind.as_str() {
        "direct" => return drop(draft.aliases.insert(name, DIRECT.into())),
        "reject" | "reject-drop" | "reject-no-drop" | "reject-tinygif" => {
            return drop(draft.aliases.insert(name, "REJECT".into()));
        }
        _ => {}
    }
    let (named, placed): (Vec<&str>, Vec<&str>) = fields.iter().skip(1).partition(|f| f.contains('='));
    let options: HashMap<String, &str> =
        named.iter().filter_map(|f| f.split_once('=')).map(|(k, v)| (k.trim().to_lowercase(), unquote(v))).collect();
    let get = |key: &str| options.get(key).copied();
    let is_on = |key: &str| get(key) == Some("true") || get(key) == Some("1");
    let (user, password) = (get("username").or(placed.get(2).copied()), get("password").or(placed.get(3).copied()));
    let hull = get("shadow-tls-password").map(|password| {
        let version = get("shadow-tls-version");
        json!({ "mode": "shadow-tls", "password": password, "host": get("shadow-tls-sni"), "version": version })
    });
    let (protocol, tls) = match kind.as_str() {
        "socks5-tls" => ("socks5", true),
        "https" => ("http", true),
        "tuic-v5" => ("tuic", true),
        // The server takes nothing without it.
        "ss" | "snell" => (kind.as_str(), false),
        _ if hull.is_some() => ("shadow-tls", false),
        other => (other, is_on("tls")),
    };
    // Surge writes the header as `Host:a.example`, and several with `|` between.
    let host = get("ws-headers").and_then(|h| h.split('|').find_map(|h| h.trim().strip_prefix("Host:")));
    let hiding = hull.clone().unwrap_or_else(|| json!({ "mode": get("obfs"), "host": get("obfs-host") }));
    draft.nodes.push(parse::clash_node(&json!({
        "name": name, "type": protocol, "server": placed.first(), "port": placed.get(1),
        "uuid": get("uuid").or(user), "username": user, "password": password,
        "cipher": get("encrypt-method"), "tls": tls, "sni": get("sni"), "skip-cert-verify": is_on("skip-cert-verify"),
        "fingerprint": get("server-cert-fingerprint-sha256"),
        "obfs": get("salamander-password").map(|_| "salamander"), "obfs-password": get("salamander-password"),
        "alpn": get("alpn").map(|a| a.split(',').collect::<Vec<_>>()), "down": get("download-bandwidth"),
        "network": is_on("ws").then_some("ws"),
        "ws-opts": { "path": get("ws-path"), "headers": host.map(|h| json!({ "Host": h.trim().trim_matches('"') })) },
        "psk": get("psk"), "version": get("version"), "reuse": is_on("reuse"),
        "plugin": hull.as_ref().map(|_| "shadow-tls").or(get("obfs").map(|_| "obfs")),
        "plugin-opts": hiding, "obfs-opts": hiding,
        "dialer-proxy": get("underlying-proxy"),
    })));
}

/// `name = select, A, B, policy-path=https://…`
fn group(name: String, value: &str, draft: &mut Draft) {
    let fields = fields(value);
    let kind = fields[0].to_lowercase();
    let choice = match kind.as_str() {
        "select" => Choice::User,
        "url-test" => Choice::Delay,
        "fallback" | "load-balance" | "smart" => {
            draft.skip(
                tr!("策略组 {name} 的类型 {kind}", "Policy group {name} of type {kind}"),
                tr!("改为选延迟最低的节点", "now chooses the node with the lowest delay"),
            );
            Choice::Delay
        }
        _ => {
            return draft.skip(
                tr!("策略组 {name}", "Policy group {name}"),
                tr!("不支持 {kind} 类型", "type {kind} is not supported"),
            );
        }
    };
    let mut group = Group { name, choice, members: vec![], providers: vec![], all: false, filter: String::new() };
    for field in fields.iter().skip(1).filter(|f| !f.is_empty()) {
        match field.split_once('=').map(|(k, v)| (k.trim().to_lowercase(), unquote(v))) {
            None => group.members.push(unquote(field).to_owned()),
            Some((key, url)) if key == "policy-path" && url.starts_with("http") => {
                draft.providers.push((group.name.clone(), url.to_owned()));
                group.providers.push(group.name.clone());
            }
            Some((key, _)) if key == "policy-path" => {
                draft.skip(
                    tr!("策略组 {} 的 policy-path", "The policy-path of policy group {}", group.name),
                    tr!("只能导入网址", "only URLs can be imported"),
                );
            }
            Some((key, value)) if key == "policy-regex-filter" => group.filter = value.to_owned(),
            Some((key, value)) if key == "include-all-proxies" => group.all = value == "true" || value == "1",
            // How it is tested, which is the same for all groups here.
            Some(_) => {}
        }
    }
    draft.groups.push(group);
}
