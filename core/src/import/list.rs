//! Sets of rules as Clash and Surge write them, which the kernel cannot read. The user writes their own
//! in the same words.

use super::rule::{fields, plain, unquote, wildcard};
use crate::rules::lower_domains;
use crate::tr;
use anyhow::{Result, anyhow, bail};
use serde_json::{Map, Value, json};
use std::net::IpAddr;

/// What a rule of the kernel takes together: any of the fields of one kind is enough, but it needs one
/// of each kind.
const KINDS: [&[&str]; 3] = [
    &["domain", "domain_suffix", "domain_keyword", "domain_regex", "ip_cidr"],
    &["port", "port_range"],
    &["process_name", "process_path", "process_path_regex"],
];

/// What a value can stand behind.
const WORDS: [&str; 8] = [
    "DOMAIN",
    "DOMAIN-SUFFIX",
    "DOMAIN-KEYWORD",
    "DOMAIN-REGEX",
    "DST-PORT",
    "PROCESS-NAME",
    "PROCESS-PATH",
    "PROCESS-PATH-REGEX",
];

/// The same in the kernel's own words. Lines it has none for are left out.
pub fn to_source(text: &str) -> Result<Value> {
    let rules = grouped(text.lines().filter_map(entry).filter_map(|line| condition(line).ok()));
    if rules.is_empty() {
        bail!(tr!("没有找到可以使用的规则", "No usable rules found"));
    }
    Ok(json!({ "version": 3, "rules": rules }))
}

/// The rules of a text the user wrote, who is told of a line that says nothing. A line can also be a rule
/// in the kernel's own words.
pub fn to_rules(text: &str) -> Result<Vec<Value>> {
    let (mut plain, mut others) = (vec![], vec![]);
    for (i, line) in text.lines().enumerate() {
        let Some(line) = entry(line) else { continue };
        let wrong = |why: String| anyhow!(tr!("第 {} 行：{why}", "Line {}: {why}", i + 1));
        if line.starts_with('{') {
            let mut rule = serde_json::from_str(line).map_err(|_| wrong(tr!("JSON 格式错误", "Malformed JSON")))?;
            lower_domains(&mut rule);
            others.push(rule);
            continue;
        }
        let rest = parts(line).get(2).copied().filter(|r| !r.eq_ignore_ascii_case("no-resolve"));
        if let Some(rest) = rest {
            return Err(wrong(tr!(
                "多了「{rest}」，每行只写一个条件",
                "“{rest}” is too much; write one condition per line"
            )));
        }
        plain.push(condition(line).map_err(wrong)?);
    }
    let rules: Vec<Value> = grouped(plain.into_iter()).into_iter().chain(others).collect();
    if rules.is_empty() {
        bail!(tr!("请至少填写一行", "Enter at least one line"));
    }
    Ok(rules)
}

/// The text that [`to_rules`] reads as these.
pub fn to_text(rules: &[Value]) -> String {
    let lines = rules.iter().flat_map(|rule| match rule.as_object().filter(|_| is_plain(rule)) {
        Some(fields) => fields.iter().flat_map(|(field, values)| lines_of(field, values)).collect(),
        None => vec![rule.to_string()],
    });
    lines.collect::<Vec<_>>().join("\n")
}

fn lines_of(field: &str, values: &Value) -> Vec<String> {
    // The kernel takes one value without a list too.
    let values = values.as_array().map_or(std::slice::from_ref(values), Vec::as_slice);
    values.iter().map(|value| line_of(field, value)).collect()
}

/// The shortest way to write it that reads as the same.
fn line_of(field: &str, value: &Value) -> String {
    let text = value.as_str().map_or_else(|| value.to_string(), str::to_owned);
    if field == "ip_cidr" {
        return text;
    }
    let own = json!({ field: [value] });
    let behind = WORDS.iter().map(|word| format!("{word},{text}"));
    let range = format!("DST-PORT,{}", text.replace(':', "-"));
    let mut ways = [text.clone(), format!("+.{text}")].into_iter().chain(behind).chain([range]);
    ways.find(|line| condition(line).is_ok_and(|c| c == own)).unwrap_or_else(|| own.to_string())
}

/// Whether any of what it has is enough.
fn is_plain(rule: &Value) -> bool {
    let is_of = |kind: &&[&str]| rule.as_object().is_some_and(|r| r.keys().all(|k| kind.contains(&k.as_str())));
    KINDS.iter().any(is_of)
}

/// One rule for all that are of a kind.
fn grouped(conditions: impl Iterator<Item = Value>) -> Vec<Value> {
    let mut found: Map<String, Value> = Map::new();
    for (field, value) in conditions.filter_map(|c| c.as_object().cloned()).flatten() {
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
    KINDS.iter().filter_map(of_kind).collect()
}

/// What a line has besides its marks and comments.
fn entry(line: &str) -> Option<&str> {
    let line = line.trim();
    let line = line.strip_prefix("- ").unwrap_or(line);
    if line.starts_with('{') {
        return Some(line);
    }
    let line = line.split(" #").next().unwrap_or(line);
    let line = unquote(line.split(" //").next().unwrap_or(line));
    let is_comment = line.starts_with(['#', ';']) || line.starts_with("//");
    (!line.is_empty() && !is_comment && line != "payload:").then_some(line)
}

/// `+.a.example`, `.a.example`, `10.0.0.0/8` or `DOMAIN-SUFFIX,a.example`.
fn condition(line: &str) -> Result<Value, String> {
    let found = match parts(line).as_slice() {
        [kind, value, ..] => plain(&kind.to_uppercase(), unquote(value))?,
        _ if line.split('/').next().is_some_and(|a| a.parse::<IpAddr>().is_ok()) => plain("IP-CIDR", line)?,
        _ => domain(&line.to_lowercase()),
    };
    found.filter(is_plain).ok_or_else(|| tr!("无法识别「{line}」", "Cannot make sense of “{line}”"))
}

/// The kind, the value, and what else there is. A pattern may have commas of its own.
fn parts(line: &str) -> Vec<&str> {
    match line.split_once(',') {
        Some((kind, pattern)) if kind.to_uppercase().ends_with("REGEX") => vec![kind, pattern],
        _ => fields(line),
    }
}

fn domain(text: &str) -> Option<Value> {
    let is_domain = |t: &str| !t.is_empty() && t.chars().all(|c| c.is_alphanumeric() || "-_.".contains(c));
    let suffix = text.strip_prefix("+.").or(text.strip_prefix('.'));
    match suffix {
        Some(suffix) => (is_domain(suffix) && !suffix.starts_with('.')).then(|| json!({ "domain_suffix": [suffix] })),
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

    #[test]
    fn what_the_user_writes_reads_the_same_again() {
        let rules = json!([
            {
                "domain": ["b.example", "10.0.0.1"], "domain_suffix": ["a.example", ".only.below.example"],
                "domain_keyword": "ads", "domain_regex": ["^a{1,3}\\.example$"], "ip_cidr": ["10.0.0.0/8", "2001:db8::/32"],
            },
            { "port": [80], "port_range": ["8000:9000", ":100"] },
            { "process_name": ["Some App", "a,b"], "process_path": ["/bin/curl"], "process_path_regex": ["^/opt/.+"] },
            { "domain": ["c.example"], "port": [443] },
            { "type": "logical", "mode": "or", "rules": [{ "source_ip_cidr": ["10.0.0.0/8"] }] },
        ]);
        let text = to_text(rules.as_array().unwrap());
        let lines: Vec<&str> = text.lines().collect();
        for line in
            ["b.example", "+.a.example", "DOMAIN-SUFFIX,.only.below.example", "DOMAIN-KEYWORD,ads", "10.0.0.0/8"]
        {
            assert!(lines.contains(&line), "{line} in {text}");
        }
        for line in ["DST-PORT,80", "DST-PORT,8000-9000", r#"{"port_range":[":100"]}"#, "PROCESS-NAME,Some App"] {
            assert!(lines.contains(&line), "{line} in {text}");
        }
        let again = to_rules(&text).unwrap();
        // What has no line of its own is a rule of its own, which matches the same.
        assert_eq!(again.len(), 7);
        assert_eq!(to_rules(&to_text(&again)).unwrap(), again);
        assert_eq!(again[0]["domain_suffix"], rules[0]["domain_suffix"]);
        assert_eq!((&again[5], &again[6]), (&rules[3], &rules[4]));
    }

    #[test]
    fn tells_the_user_of_a_line_that_says_nothing() {
        let error = |text: &str| to_rules(text).unwrap_err().to_string();
        assert_eq!(error("# mine\na.example\nhttps://b.example/x"), "第 3 行：无法识别「https://b.example/x」");
        assert_eq!(error("10.0.0.0/40"), "第 1 行：IP 格式错误：10.0.0.0/40");
        assert_eq!(error("\nDST-PORT,80,443"), "第 2 行：多了「443」，每行只写一个条件");
        assert_eq!(error("GEOSITE,cn"), "第 1 行：无法识别「GEOSITE,cn」");
        assert_eq!(error("SRC-PORT,1"), "第 1 行：无法识别「SRC-PORT,1」");
        assert_eq!(error("{\"domain\""), "第 1 行：JSON 格式错误");
        assert_eq!(error("# nothing yet\n"), "请至少填写一行");
        assert!(to_rules("IP-CIDR,10.0.0.0/8,no-resolve\n- '+.a.example' # mine").is_ok());
    }
}
