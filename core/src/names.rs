//! Names the user has an answer for: fixed addresses, or a DNS server of their own. The template keeps the
//! text as it was written, under a key of the app's own.

use crate::config::is_added;
use crate::options;
use crate::rules::{rules_mut, target};
use crate::tr;
use anyhow::{Context, Result, anyhow, bail};
use serde_json::{Value, json};
use std::net::IpAddr;

const KEY: &str = "names";
/// What stands between a name and the address of its DNS server.
const DNS: &str = "dns";
const TAG: &str = "names-";

#[derive(Debug, Clone, PartialEq)]
enum To {
    Addresses(Vec<IpAddr>),
    /// A server as the kernel's config has it.
    Server(Value),
}

/// `a.example`, `+.a.example` with its subdomains, or `*.a.example` for these alone.
#[derive(Debug, Clone, PartialEq)]
struct Entry {
    name: String,
    to: To,
}

pub fn read(template: &Value) -> String {
    template[KEY].as_str().unwrap_or_default().to_owned()
}

pub fn write(template: &mut Value, text: &str) -> Result<()> {
    parse(text)?;
    let fields = template.as_object_mut().context(tr!("模板格式错误", "The template is damaged"))?;
    match text.trim() {
        "" => drop(fields.shift_remove(KEY)),
        text => drop(fields.insert(KEY.into(), json!(text))),
    }
    Ok(())
}

/// Lines as `a.example 192.0.2.1`, `192.0.2.1 a.example b.example` as in a hosts file, or
/// `+.a.example dns 192.0.2.53`. Only a server can answer for many names: the kernel's own answers have the
/// name written in them, and programs take none that is of another.
fn parse(text: &str) -> Result<Vec<Entry>> {
    let mut all: Vec<Entry> = vec![];
    for (i, line) in text.lines().enumerate() {
        let line = line.split('#').next().unwrap_or_default().trim();
        if line.is_empty() {
            continue;
        }
        for entry in entries(line).map_err(|why| anyhow!(tr!("第 {} 行：{why}", "Line {}: {why}", i + 1)))? {
            if entry.is_wild() && matches!(entry.to, To::Addresses(_)) {
                bail!(tr!(
                    "第 {} 行：{} 代表多个域名，只能指定 DNS，固定 IP 要写完整的域名",
                    "Line {}: {} stands for many domains, which only a DNS server can answer for. Give a whole domain an IP",
                    i + 1,
                    entry.name
                ));
            }
            // A hosts file has a line for each address of a name.
            match (all.iter_mut().find(|e| e.name == entry.name).map(|e| &mut e.to), entry.to) {
                (Some(To::Addresses(known)), To::Addresses(more)) => known.extend(more),
                (Some(_), _) => {
                    bail!(tr!("第 {} 行：{} 前面已经有了", "Line {}: {} is there already", i + 1, entry.name))
                }
                (None, to) => all.push(Entry { name: entry.name, to }),
            }
        }
    }
    // The first match counts, and a name of its own is meant more than all below another.
    all.sort_by_key(|e| (e.is_wild(), std::cmp::Reverse(e.name.len())));
    Ok(all)
}

fn entries(line: &str) -> Result<Vec<Entry>, String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    if let Ok(address) = words[0].parse::<IpAddr>() {
        let names = words[1..].iter().map(|n| name(n)).collect::<Result<Vec<_>, _>>()?;
        if names.is_empty() {
            return Err(tr!("缺少域名", "the domain is missing"));
        }
        return Ok(names.into_iter().map(|name| Entry { name, to: To::Addresses(vec![address]) }).collect());
    }
    let to = match &words[1..] {
        [] => return Err(tr!("缺少 IP", "the IP is missing")),
        [dns, server] if dns.eq_ignore_ascii_case(DNS) => {
            To::Server(Value::Object(options::server(server).map_err(|e| format!("{e:#}"))?))
        }
        addresses => To::Addresses(
            addresses
                .iter()
                .map(|a| a.parse().map_err(|_| tr!("IP 格式错误：{a}", "malformed IP: {a}")))
                .collect::<Result<_, _>>()?,
        ),
    };
    Ok(vec![Entry { name: name(words[0])?, to }])
}

fn name(text: &str) -> Result<String, String> {
    let text = text.trim_end_matches('.').to_lowercase();
    let bare = text.strip_prefix("+.").or(text.strip_prefix("*.")).unwrap_or(&text);
    let is_label = |l: &str| !l.is_empty() && l.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_');
    if bare.split('.').all(is_label) {
        Ok(text)
    } else {
        Err(tr!("域名格式错误：{text}", "malformed domain: {text}"))
    }
}

impl Entry {
    fn is_wild(&self) -> bool {
        self.name.starts_with(['+', '*'])
    }

    /// What the kernel knows the name by, with more fields to come.
    fn rule(&self) -> Value {
        match self.name.split_at_checked(2) {
            Some(("+.", rest)) => json!({ "domain_suffix": [rest] }),
            Some(("*.", rest)) => json!({ "domain_suffix": [format!(".{rest}")] }),
            _ => json!({ "domain": [self.name] }),
        }
    }

    fn with(&self, more: Value) -> Value {
        let mut rule = self.rule();
        rule.as_object_mut().into_iter().zip(more.as_object()).for_each(|(rule, more)| rule.extend(more.clone()));
        rule
    }
}

/// The steps among the rules that look up these names.
fn lookups(entries: &[Entry]) -> Vec<Value> {
    entries.iter().map(|e| e.with(json!({ "action": "resolve" }))).collect()
}

/// Those that [`open`] adds to this template, which are none of the user's rules.
pub(crate) fn steps(template: &Value) -> Vec<Value> {
    parse(&read(template)).map(|entries| lookups(&entries)).unwrap_or_default()
}

/// Puts the answers into a config, before all other rules for DNS. Connections by name get theirs too.
pub(crate) fn open(config: &mut Value) -> Result<()> {
    let entries = parse(&read(config))?;
    config.as_object_mut().context(tr!("模板格式错误", "The template is damaged"))?.shift_remove(KEY);
    if entries.is_empty() {
        return Ok(());
    }
    let (mut servers, mut answers) = (vec![], vec![]);
    for entry in &entries {
        match &entry.to {
            To::Addresses(all) => {
                let records = |kind: &str, is_wanted: fn(&IpAddr) -> bool| {
                    let answer: Vec<String> = all
                        .iter()
                        .filter(|a| is_wanted(a))
                        .map(|a| format!("{}. 60 IN {kind} {a}", entry.name))
                        .collect();
                    entry.with(json!({ "query_type": [kind], "action": "predefined", "answer": answer }))
                };
                answers.push(records("A", IpAddr::is_ipv4));
                answers.push(records("AAAA", IpAddr::is_ipv6));
                // Anything else would tell of the address that others know.
                answers.push(entry.with(json!({ "action": "predefined" })));
            }
            To::Server(server) => {
                let mut server = server.clone();
                let tag = format!("{TAG}{}", servers.len());
                server["tag"] = json!(tag);
                servers.push(server);
                answers.push(entry.with(json!({ "server": tag })));
            }
        }
    }
    let dns = config["dns"].as_object_mut().context(tr!("模板缺少 dns", "The template has no dns"))?;
    for (key, mut new, is_first) in [("servers", servers, false), ("rules", answers, true)] {
        let old = dns.get(key).and_then(Value::as_array).cloned().unwrap_or_default();
        let at = if is_first { 0 } else { old.len() };
        let mut all = old;
        all.splice(at..at, new.drain(..));
        dns.insert(key.into(), Value::Array(all));
    }
    // What goes out directly would ask the server for all other names.
    let found = lookups(&entries);
    let rules = rules_mut(config)?;
    let at = rules.iter().position(|r| target(r).is_some() && !is_added(r)).unwrap_or(rules.len());
    rules.splice(at..at, found);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_people_write() {
        let text = "# home\nnas.example 192.0.2.10 # the box\n2001:db8::1 nas.example\n*.dev.example dns 127.0.0.1:5353\n\n\
                    192.0.2.11 a.example b.example\n+.corp.example DNS 192.0.2.53\ngit.corp.example dns https://192.0.2.54/q";
        let all = parse(text).unwrap();
        let names: Vec<_> = all.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(
            names,
            ["git.corp.example", "nas.example", "a.example", "b.example", "+.corp.example", "*.dev.example"]
        );
        assert_eq!(all[1].to, To::Addresses(vec!["192.0.2.10".parse().unwrap(), "2001:db8::1".parse().unwrap()]));
        assert_eq!(all[4].to, To::Server(json!({ "type": "udp", "server": "192.0.2.53" })));
        assert_eq!(all[0].to, To::Server(json!({ "type": "https", "server": "192.0.2.54", "path": "/q" })));
        for (text, why) in [
            ("a.example", "第 1 行：缺少 IP"),
            ("\n192.0.2.1", "第 2 行：缺少域名"),
            ("a.example 1.2.3", "第 1 行：IP 格式错误：1.2.3"),
            ("+.a.example 192.0.2.1", "第 1 行：+.a.example 代表多个域名，只能指定 DNS，固定 IP 要写完整的域名"),
            ("a/b 192.0.2.1", "第 1 行：域名格式错误：a/b"),
            ("a.example 192.0.2.1\na.example dns 192.0.2.2", "第 2 行：a.example 前面已经有了"),
        ] {
            assert_eq!(parse(text).unwrap_err().to_string(), why);
        }
        assert!(parse("a.example dns dns.example").is_err());
    }

    #[test]
    fn answers_before_anything_else() {
        let mut t = json!({
            "dns": { "servers": [{ "type": "udp", "tag": "cn", "server": "223.5.5.5" }], "rules": [{ "server": "cn" }] },
            "route": { "rules": [
                { "action": "sniff" },
                { "domain": ["x.example"], "action": "route", "outbound": "DIRECT" },
            ] },
        });
        let before = t.clone();
        write(&mut t, "nas.example 192.0.2.10\n+.corp.example dns 192.0.2.53").unwrap();
        assert_eq!(read(&t), "nas.example 192.0.2.10\n+.corp.example dns 192.0.2.53");
        let mut config = t.clone();
        open(&mut config).unwrap();
        assert!(config.get(KEY).is_none());
        let rules = config["dns"]["rules"].as_array().unwrap();
        assert_eq!(rules.len(), 5);
        assert_eq!(rules[0]["answer"], json!(["nas.example. 60 IN A 192.0.2.10"]));
        assert_eq!(rules[1]["answer"], json!([]));
        assert_eq!(rules[3], json!({ "domain_suffix": ["corp.example"], "server": "names-0" }));
        assert_eq!(config["dns"]["servers"][1]["server"], "192.0.2.53");
        assert_eq!(config["route"]["rules"][1], json!({ "domain": ["nas.example"], "action": "resolve" }));
        assert_eq!(config["route"]["rules"][3]["outbound"], "DIRECT");
        write(&mut t, " \n").unwrap();
        assert_eq!(t, before);
    }
}
