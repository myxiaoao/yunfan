//! Sets of rules as Clash and Surge write them, which the kernel cannot read.

use super::rule::{fields, plain, unquote, wildcard};
use anyhow::{Result, bail};
use serde_json::{Map, Value, json};
use std::net::IpAddr;

/// What a rule of the kernel takes together: any of the fields of one kind is enough, but it needs one
/// of each kind.
const KINDS: [&[&str]; 3] = [
    &["domain", "domain_suffix", "domain_keyword", "domain_regex", "ip_cidr"],
    &["port", "port_range"],
    &["process_name", "process_path", "process_path_regex"],
];

/// The same in the kernel's own words. Lines it has none for are left out.
pub fn to_source(text: &str) -> Result<Value> {
    let mut found: Map<String, Value> = Map::new();
    for (field, value) in text.lines().filter_map(entry).flatten() {
        let values = found.entry(field).or_insert_with(|| json!([]));
        if let (Some(values), Value::Array(new)) = (values.as_array_mut(), value) {
            values.extend(new);
        }
    }
    let of_kind = |fields: &&[&str]| -> Option<Value> {
        let own: Map<String, Value> =
            fields.iter().filter_map(|f| Some((f.to_string(), found.get(*f)?.clone()))).collect();
        (!own.is_empty()).then_some(Value::Object(own))
    };
    let rules: Vec<Value> = KINDS.iter().filter_map(of_kind).collect();
    if rules.is_empty() {
        bail!("没有找到可以使用的规则");
    }
    Ok(json!({ "version": 3, "rules": rules }))
}

/// `- '+.a.example'`, `.a.example`, `10.0.0.0/8` or `DOMAIN-SUFFIX,a.example`.
fn entry(line: &str) -> Option<Map<String, Value>> {
    let line = line.trim();
    let line = line.strip_prefix("- ").unwrap_or(line);
    let line = line.split(" #").next().unwrap_or(line);
    let line = unquote(line.split(" //").next().unwrap_or(line));
    if line.is_empty() || line.starts_with(['#', ';', '/']) || line == "payload:" {
        return None;
    }
    let condition = match fields(line).as_slice() {
        [kind, value, ..] => plain(&kind.to_uppercase(), unquote(value)).ok()??,
        _ if line.split('/').next().is_some_and(|a| a.parse::<IpAddr>().is_ok()) => plain("IP-CIDR", line).ok()??,
        _ => domain(line)?,
    };
    match condition {
        Value::Object(condition) => Some(condition),
        _ => None,
    }
}

fn domain(text: &str) -> Option<Value> {
    let is_domain = |t: &str| !t.is_empty() && t.chars().all(|c| c.is_alphanumeric() || "-_.".contains(c));
    let suffix = text.strip_prefix("+.").or(text.strip_prefix('.'));
    match suffix {
        Some(suffix) => is_domain(suffix).then(|| json!({ "domain_suffix": [suffix] })),
        None if is_domain(text) => Some(json!({ "domain": [text] })),
        None if is_domain(&text.replace('*', "")) => Some(json!({ "domain_regex": [wildcard(text)] })),
        None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_each_way_to_write_a_set() {
        let text = "# about\npayload:\n  - '+.a.example'\n  - \"b.example\"\n  - '*.c.example'\n  - 10.0.0.0/8\n.d.example\n\
                    DOMAIN-KEYWORD,ads # why\nIP-CIDR6,2001:db8::/32,no-resolve\nDST-PORT,80\nPROCESS-NAME,curl\n\
                    USER-AGENT,x\n// more\n<html lang=\"en\">";
        assert_eq!(
            to_source(text).unwrap()["rules"],
            json!([
                {
                    "domain": ["b.example"], "domain_suffix": ["a.example", "d.example"], "domain_keyword": ["ads"],
                    "domain_regex": ["^.*\\.c\\.example$"], "ip_cidr": ["10.0.0.0/8", "2001:db8::/32"],
                },
                { "port": [80] },
                { "process_name": ["curl"] },
            ])
        );
        assert!(to_source("<html>\n<body>404 not found</body>").is_err());
    }
}
