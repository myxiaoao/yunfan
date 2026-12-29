//! Rules that never take anything, as rules before them take all they match.
//!
//! Only what is sure is told: a rule that stays, matches by one kind of thing, and is covered whatever the
//! traffic is. What other rules resolve or sniff is not guessed at.

use crate::rules::{self, GROUP, bare, describe, key, rules, target};
use crate::{rule_groups, rule_sets};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::net::IpAddr;
use std::path::Path;

#[derive(Debug, PartialEq)]
pub struct Covered {
    /// That of [`crate::rules::Rule`].
    pub key: String,
    /// The rules that take its traffic, in words.
    pub by: Vec<String>,
}

/// One thing a rule matches: its kind, and the value.
type Item = (String, String);

/// What the kernel puts together with "or" in one rule.
const PLACES: [&str; 5] = ["domain", "domain_suffix", "domain_keyword", "domain_regex", "ip_cidr"];
const OTHERS: [&str; 5] = ["port", "port_range", "process_name", "process_path_regex", "rule_set"];

/// All of a rule set, or of a rule.
#[derive(Default)]
struct Content {
    items: Vec<Item>,
    /// Whether that is all it matches: some rules of a set may be more than a list.
    is_whole: bool,
}

/// What a rule takes, to be asked about many things.
#[derive(Default)]
struct Net {
    all: HashSet<Item>,
    keywords: Vec<String>,
    addresses: Vec<(IpAddr, u8)>,
    ports: Vec<(u16, u16)>,
}

/// The rules that never match, in their order. `binary` reads the rule sets that were downloaded.
pub fn list(template: &Value, dir: &Path, binary: &Path) -> Vec<Covered> {
    let counts = |rule: &&(usize, &Value)| {
        let group = rule.1[GROUP].as_str().unwrap_or_default();
        target(rule.1).is_some() && !rules::is_off(rule.1) && !rule_groups::is_paused(template, group)
    };
    let all: Vec<(usize, &Value)> = rules(template).iter().enumerate().filter(|r| counts(&r)).collect();
    let sets = read_sets(template, dir, binary);
    let mut before: Vec<(&Value, Net)> = vec![];
    let mut covered = vec![];
    for (index, rule) in all {
        let content = content_of(rule, &sets);
        if content.is_whole && !content.items.is_empty() {
            let mut by: Vec<&Value> = vec![];
            let is_covered = content.items.iter().all(|item| {
                let taker = before.iter().find(|(_, net)| net.takes(item)).map(|(rule, _)| *rule);
                if let Some(rule) = taker.filter(|rule| !by.contains(rule)) {
                    by.push(rule);
                }
                taker.is_some()
            });
            if is_covered {
                covered.push(Covered { key: key(index, rule), by: by.into_iter().map(describe).collect() });
            }
        }
        // One that ends gives its traffic back.
        if rule["until"].is_null() {
            before.push((rule, Net::new(content.items)));
        }
    }
    covered
}

/// What a rule matches, the rule sets it names opened.
fn content_of(rule: &Value, sets: &HashMap<&str, Content>) -> Content {
    let Some(items) = items_of(&bare(rule)) else { return Content::default() };
    let mut content = Content { items: vec![], is_whole: true };
    for item in items {
        let set = sets.get(item.1.as_str()).filter(|_| item.0 == "rule_set");
        if item.0 == "rule_set" {
            // One that is not all known counts by its name: the same again takes nothing.
            content.items.extend(set.iter().flat_map(|s| s.items.iter().cloned()));
            if set.is_none_or(|s| !s.is_whole) {
                content.items.push(item);
            }
        } else {
            content.items.push(item);
        }
    }
    content
}

/// The things of a rule that is only a list of them; `None` for one that asks for more at once.
fn items_of(rule: &Value) -> Option<Vec<Item>> {
    let fields = rule.as_object().filter(|f| !f.is_empty())?;
    let is_list = fields.keys().all(|k| PLACES.contains(&k.as_str()))
        || (fields.len() == 1 && fields.keys().all(|k| OTHERS.contains(&k.as_str())));
    let text = |v: &Value| v.as_str().map(str::to_lowercase).or(v.as_u64().map(|n| n.to_string()));
    let mut items = vec![];
    for (kind, value) in fields.iter().filter(|_| is_list) {
        let values = value.as_array().map_or(std::slice::from_ref(value), Vec::as_slice);
        // The names of sets and programs count as they are written.
        let exact = |v: &Value| {
            if PLACES.contains(&kind.as_str()) { text(v) } else { v.as_str().map(str::to_owned).or(text(v)) }
        };
        items.extend(values.iter().filter_map(|v| Some((kind.clone(), exact(v)?))));
    }
    is_list.then_some(items)
}

fn read_sets<'a>(template: &'a Value, dir: &Path, binary: &Path) -> HashMap<&'a str, Content> {
    let used: HashSet<String> = rules(template)
        .iter()
        .filter_map(|r| items_of(&bare(r)))
        .flatten()
        .filter(|(kind, _)| kind == "rule_set")
        .map(|(_, name)| name)
        .collect();
    let sets = template["route"]["rule_set"].as_array().into_iter().flatten();
    let named = sets.filter_map(|set| Some((set["tag"].as_str()?, set))).filter(|(tag, _)| used.contains(*tag));
    std::thread::scope(|scope| {
        let reads: Vec<_> =
            named.map(|(tag, set)| (tag, scope.spawn(|| rule_sets::content(set, dir, binary)))).collect();
        let read = |(tag, rules): (_, std::thread::ScopedJoinHandle<Option<Vec<Value>>>)| {
            let rules = rules.join().ok().flatten()?;
            let mut content = Content { items: vec![], is_whole: true };
            for rule in &rules {
                match items_of(rule) {
                    Some(items) => content.items.extend(items),
                    None => content.is_whole = false,
                }
            }
            Some((tag, content))
        };
        reads.into_iter().filter_map(read).collect()
    })
}

impl Net {
    fn new(items: Vec<Item>) -> Self {
        let mut net = Self::default();
        for (kind, value) in &items {
            match kind.as_str() {
                "domain_keyword" => net.keywords.push(value.clone()),
                "ip_cidr" => net.addresses.extend(network(value)),
                "port" | "port_range" => net.ports.extend(range(value)),
                _ => {}
            }
        }
        net.all = items.into_iter().collect();
        net
    }

    fn has(&self, kind: &str, value: &str) -> bool {
        self.all.contains(&(kind.to_owned(), value.to_owned()))
    }

    /// Whether all that the item matches is taken.
    fn takes(&self, (kind, value): &Item) -> bool {
        if self.has(kind, value) {
            return true;
        }
        let has_keyword = || self.keywords.iter().any(|k| value.contains(k.as_str()));
        match kind.as_str() {
            "domain" => self.takes_name(value) || has_keyword(),
            "domain_suffix" => {
                // With a dot before it, it is only the names under it.
                let name = value.trim_start_matches('.');
                self.has("domain_suffix", name) || self.takes_under(name) || has_keyword()
            }
            "domain_keyword" => has_keyword(),
            "ip_cidr" => network(value).is_some_and(|inner| self.addresses.iter().any(|outer| holds(*outer, inner))),
            "port" | "port_range" => {
                range(value).is_some_and(|(from, to)| self.ports.iter().any(|(a, b)| *a <= from && to <= *b))
            }
            _ => false,
        }
    }

    fn takes_name(&self, name: &str) -> bool {
        self.has("domain_suffix", name) || self.takes_under(name)
    }

    /// Whether the names above this one take it with all that is under them.
    fn takes_under(&self, name: &str) -> bool {
        let above = std::iter::successors(name.split_once('.'), |(_, rest)| rest.split_once('.')).map(|(_, rest)| rest);
        above.into_iter().any(|up| self.has("domain_suffix", up) || self.has("domain_suffix", &format!(".{up}")))
    }
}

/// `8000:9000`, or one port.
fn range(text: &str) -> Option<(u16, u16)> {
    let (from, to) = text.split_once(':').unwrap_or((text, text));
    Some((
        if from.is_empty() { 0 } else { from.parse().ok()? },
        if to.is_empty() { u16::MAX } else { to.parse().ok()? },
    ))
}

fn network(text: &str) -> Option<(IpAddr, u8)> {
    let (address, length) = text.split_once('/').map_or((text, None), |(a, l)| (a, Some(l)));
    let address: IpAddr = address.parse().ok()?;
    let most = if address.is_ipv4() { 32 } else { 128 };
    Some((address, length.map_or(Some(most), |l| l.parse().ok().filter(|l| *l <= most))?))
}

fn holds(outer: (IpAddr, u8), inner: (IpAddr, u8)) -> bool {
    let bits = |address: IpAddr| match address {
        IpAddr::V4(a) => u128::from(a.to_bits()) << 96,
        IpAddr::V6(a) => a.to_bits(),
    };
    let differ = bits(outer.0) ^ bits(inner.0);
    outer.0.is_ipv4() == inner.0.is_ipv4() && outer.1 <= inner.1 && differ.leading_zeros() >= u32::from(outer.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn covered(rules: Value) -> Vec<(usize, Vec<String>)> {
        let sets = json!([
            { "tag": "own", "rules": [{ "domain_suffix": ["b.example"], "ip_cidr": ["192.0.2.0/24"] }] },
            { "tag": "mixed", "rules": [{ "domain": ["c.example"] }, { "domain": ["d.example"], "port": 80 }] },
            { "tag": "missing", "type": "remote", "url": "https://a.example/x.srs" },
        ]);
        let template = json!({ "route": { "rules": rules, "rule_set": sets }, "paused_groups": ["off"] });
        let found = list(&template, Path::new("/nowhere"), Path::new("/nowhere"));
        found.into_iter().map(|c| (c.key.split(':').next().unwrap().parse().unwrap(), c.by)).collect()
    }

    fn rule(kind: &str, value: Value) -> Value {
        json!({ kind: value, "outbound": "X" })
    }

    fn indexes(rules: Value) -> Vec<usize> {
        covered(rules).into_iter().map(|(i, _)| i).collect()
    }

    #[test]
    fn finds_what_a_wider_rule_takes() {
        let all = json!([
            rule("domain_suffix", json!("a.example")),
            rule("domain", json!("www.a.example")),
            rule("domain_suffix", json!(["x.a.example", "a.example"])),
            rule("domain_suffix", json!("nota.example")),
            rule("domain_keyword", json!("track")),
            rule("domain", json!("track.c.example")),
            rule("ip_cidr", json!("10.0.0.0/8")),
            rule("ip_cidr", json!("10.1.0.0/16")),
            rule("ip_cidr", json!("0.0.0.0/0")),
            rule("port_range", json!("8000:9000")),
            rule("port", json!(8080)),
            rule("port", json!(80)),
        ]);
        assert_eq!(indexes(all.clone()), [1, 2, 5, 7, 10]);
        assert!(covered(all)[0].1[0].contains("a.example"));
    }

    #[test]
    fn looks_into_rule_sets() {
        let all = json!([
            rule("rule_set", json!("own")),
            rule("domain", json!("www.b.example")),
            rule("rule_set", json!("mixed")),
            rule("domain", json!("c.example")),
            rule("domain", json!("d.example")),
            rule("rule_set", json!("missing")),
            rule("rule_set", json!("missing")),
        ]);
        // The same set again takes nothing, though what is in it is not known.
        assert_eq!(indexes(all), [1, 3, 6]);
        let all = json!([
            rule("domain_suffix", json!("b.example")),
            rule("ip_cidr", json!("192.0.0.0/16")),
            rule("rule_set", json!("own")),
        ]);
        assert_eq!(covered(all)[0].1.len(), 2);
    }

    #[test]
    fn keeps_quiet_when_it_is_not_sure() {
        let all = json!([
            // Asks for more at once.
            { "domain_suffix": "a.example", "port": 443, "outbound": "X" },
            { "domain_suffix": "b.example", "invert": true, "outbound": "X" },
            // Does not count now, or ends.
            { "domain_suffix": "c.example", "group": "off", "outbound": "X" },
            { "domain_suffix": "d.example", "until": 9, "outbound": "X" },
            { "action": "sniff", "domain_suffix": "e.example" },
            // Only what is under it, and not itself.
            rule("domain_suffix", json!(".f.example")),
            rule("domain", json!("a.example")),
            rule("domain", json!("b.example")),
            rule("domain", json!("c.example")),
            rule("domain", json!("d.example")),
            rule("domain", json!("e.example")),
            rule("domain", json!("f.example")),
        ]);
        assert_eq!(indexes(all), [0; 0]);
    }
}
