//! Rules as Clash and Surge write them: `DOMAIN-SUFFIX,a.example,PROXY`.

use crate::rules::lower_domains;
use crate::tr;
use fancy_regex::Regex;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::LazyLock;

/// Where the common sets are, in the kernel's own format.
const COMMON: &str = "https://raw.githubusercontent.com/MetaCubeX/meta-rules-dat/sing/geo";

/// Why the last rule stays out unless the user wants it.
pub fn rest_stays() -> String {
    tr!("“其他流量”保持现在的设置", "“Other traffic” stays as it is")
}

/// Reads the rules of one file, and collects the sets they name.
#[derive(Default)]
pub struct Reader {
    /// Where the file sends what no rule takes.
    pub rest: Option<String>,
    /// The addresses of the sets that the file has names for.
    pub named: HashMap<String, String>,
    /// The name wanted for each set in use, by its address.
    pub sets: Vec<(String, String)>,
}

impl Reader {
    /// The condition and the policy.
    pub fn rule(&mut self, line: &str) -> Result<(Value, String), String> {
        let fields = fields(line);
        let kind = fields[0].to_uppercase();
        if matches!(kind.as_str(), "MATCH" | "FINAL") {
            self.rest = fields.get(1).map(|policy| unquote(policy).to_owned());
            return Err(rest_stays());
        }
        let (Some(value), Some(policy)) = (fields.get(1), fields.get(2)) else {
            return Err(tr!("规则不完整", "the rule is incomplete"));
        };
        Ok((self.condition(&kind, unquote(value))?, unquote(policy).to_owned()))
    }

    fn condition(&mut self, kind: &str, value: &str) -> Result<Value, String> {
        if let Some(condition) = plain(kind, value)? {
            return Ok(condition);
        }
        match kind {
            "GEOSITE" => Ok(self.set(&common("geosite", value), value)),
            "GEOIP" if value.eq_ignore_ascii_case("LAN") => Ok(self.set(&common("geoip", "private"), "geoip-private")),
            "GEOIP" => {
                let place = value.to_lowercase();
                Ok(self.set(&common("geoip", &place), &format!("geoip-{place}")))
            }
            "RULE-SET" | "DOMAIN-SET" => {
                let url = self.named.get(value).cloned().unwrap_or_else(|| value.to_owned());
                if !url.starts_with("http") {
                    return Err(tr!("没有规则集「{value}」的网址", "there is no URL for the rule set “{value}”"));
                }
                let name = if url == value { file_name(&url) } else { value.to_owned() };
                Ok(self.set(&readable(&url)?, &name))
            }
            "AND" | "OR" => {
                let parts =
                    fields(inner(value)).into_iter().map(|part| self.part(part)).collect::<Result<Vec<_>, _>>()?;
                Ok(json!({ "type": "logical", "mode": kind.to_lowercase(), "rules": parts }))
            }
            "NOT" => {
                let mut part = self.part(inner(value))?;
                part["invert"] = json!(part["invert"] != true);
                Ok(part)
            }
            _ => Err(tr!("不支持 {kind} 规则", "{kind} rules are not supported")),
        }
    }

    /// `(DOMAIN,a.example)` inside another rule.
    fn part(&mut self, text: &str) -> Result<Value, String> {
        let (kind, value) = inner(text).split_once(',').ok_or(tr!("规则不完整", "the rule is incomplete"))?;
        self.condition(&kind.trim().to_uppercase(), unquote(value))
    }

    fn set(&mut self, url: &str, name: &str) -> Value {
        if self.sets.iter().all(|(known, _)| known != url) {
            self.sets.push((url.to_owned(), name.to_owned()));
        }
        json!({ "rule_set": [url] })
    }
}

/// A condition that needs no set and holds no other; `None` for the kinds that do.
pub fn plain(kind: &str, value: &str) -> Result<Option<Value>, String> {
    if value.is_empty() {
        return Err(tr!("规则不完整", "the rule is incomplete"));
    }
    let field = match kind {
        "DOMAIN" | "HOST" => "domain",
        "DOMAIN-SUFFIX" | "HOST-SUFFIX" => "domain_suffix",
        "DOMAIN-KEYWORD" | "HOST-KEYWORD" => "domain_keyword",
        "DOMAIN-REGEX" => "domain_regex",
        "DOMAIN-WILDCARD" | "HOST-WILDCARD" => {
            return Ok(Some(json!({ "domain_regex": [wildcard(&value.to_lowercase())] })));
        }
        "IP-CIDR" | "IP-CIDR6" => return Ok(Some(json!({ "ip_cidr": [network(value)?] }))),
        "SRC-IP-CIDR" | "SRC-IP" => return Ok(Some(json!({ "source_ip_cidr": [network(value)?] }))),
        "DST-PORT" | "DEST-PORT" => return Ok(Some(ports(value, "port")?)),
        "SRC-PORT" => return Ok(Some(ports(value, "source_port")?)),
        "PROCESS-NAME" if value.contains('/') => "process_path",
        "PROCESS-NAME" => "process_name",
        "PROCESS-PATH" => "process_path",
        "PROCESS-PATH-REGEX" => "process_path_regex",
        "NETWORK" | "PROTOCOL" if matches!(value.to_uppercase().as_str(), "TCP" | "UDP") => {
            return Ok(Some(json!({ "network": [value.to_lowercase()] })));
        }
        "GEOSITE" | "GEOIP" | "RULE-SET" | "DOMAIN-SET" | "AND" | "OR" | "NOT" => return Ok(None),
        "USER-AGENT" | "URL-REGEX" => {
            return Err(tr!(
                "{kind} 需要解密 HTTPS，云帆不做",
                "{kind} needs HTTPS decryption, which Yunfan does not do"
            ));
        }
        _ => return Err(tr!("不支持 {kind} 规则", "{kind} rules are not supported")),
    };
    let mut condition = json!({ field: [value] });
    lower_domains(&mut condition);
    Ok(Some(condition))
}

/// The commas outside brackets and quotes part the fields.
pub fn fields(text: &str) -> Vec<&str> {
    let (mut fields, mut start, mut depth, mut quote) = (vec![], 0, 0, None);
    for (i, c) in text.char_indices() {
        match (quote, c) {
            (Some(q), _) if q == c => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '(') => depth += 1,
            (None, ')') => depth -= 1,
            (None, ',') if depth == 0 => {
                fields.push(text[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    fields.push(text[start..].trim());
    fields
}

pub fn unquote(text: &str) -> &str {
    let text = text.trim();
    let within = |quote: char| text.strip_prefix(quote)?.strip_suffix(quote);
    within('"').or(within('\'')).unwrap_or(text)
}

fn inner(text: &str) -> &str {
    let text = text.trim();
    text.strip_prefix('(').and_then(|t| t.strip_suffix(')')).unwrap_or(text)
}

fn network(value: &str) -> Result<String, String> {
    let (address, bits) = value.split_once('/').map_or((value, None), |(a, b)| (a, Some(b)));
    let wrong = || tr!("IP 格式错误：{value}", "malformed IP: {value}");
    let address: IpAddr = address.parse().map_err(|_| wrong())?;
    let most = if address.is_ipv4() { 32 } else { 128 };
    let bits = bits.map_or(Ok(most), str::parse::<u8>).ok().filter(|b| *b <= most).ok_or_else(wrong)?;
    Ok(format!("{address}/{bits}"))
}

/// `443`, `8000-9000`, or several of them.
fn ports(value: &str, field: &str) -> Result<Value, String> {
    let (mut single, mut ranges) = (vec![], vec![]);
    let port =
        |text: &str| text.trim().parse::<u16>().map_err(|_| tr!("端口格式错误：{value}", "malformed port: {value}"));
    for part in value.split(['/', ',']) {
        match part.split_once('-') {
            Some((from, to)) => ranges.push(format!("{}:{}", port(from)?, port(to)?)),
            None => single.push(port(part)?),
        }
    }
    let mut condition = json!({});
    if !single.is_empty() {
        condition[field] = json!(single);
    }
    if !ranges.is_empty() {
        condition[format!("{field}_range")] = json!(ranges);
    }
    Ok(condition)
}

/// `*` for any text and `?` for one character, as a regular expression.
pub fn wildcard(value: &str) -> String {
    let escaped = fancy_regex::escape(value);
    format!("^{}$", escaped.replace(r"\*", ".*").replace(r"\?", "."))
}

fn common(kind: &str, name: &str) -> String {
    format!("{COMMON}/{kind}/{}.srs", name.to_lowercase())
}

/// The address of the same rules in a form that can be read here.
pub fn readable(url: &str) -> Result<String, String> {
    static KNOWN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"meta-rules-dat.*/(geosite|geoip)/([^/?]+)\.\w+(?:\?.*)?$").expect("valid pattern")
    });
    if let Ok(Some(found)) = KNOWN.captures(url) {
        return Ok(common(&found[1], &found[2]));
    }
    if url.split('?').next().is_some_and(|u| u.ends_with(".mrs")) {
        return Err(tr!("mrs 格式的规则集只有 mihomo 能读", "only mihomo can read rule sets in the mrs format"));
    }
    Ok(url.to_owned())
}

/// `https://a.example/x/Ads.list` gives `Ads`.
fn file_name(url: &str) -> String {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let name = path.rsplit('/').next().unwrap_or(path);
    let name = name.rsplit_once('.').map_or(name, |(name, _)| name);
    if name.is_empty() { "imported".into() } else { name.replace(char::is_whitespace, "-") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_only_what_has_a_word_for_the_user() {
        let kinds = [
            ("DOMAIN", "a.example"),
            ("DOMAIN-SUFFIX", "a.example"),
            ("DOMAIN-KEYWORD", "a"),
            ("DOMAIN-REGEX", "a"),
            ("DOMAIN-WILDCARD", "*.a.example"),
            ("IP-CIDR", "192.0.2.0/24"),
            ("SRC-IP-CIDR", "192.0.2.0/24"),
            ("DST-PORT", "443/8000-9000"),
            ("SRC-PORT", "443/8000-9000"),
            ("PROCESS-NAME", "curl"),
            ("PROCESS-PATH", "/usr/bin/curl"),
            ("PROCESS-PATH-REGEX", "curl"),
            ("NETWORK", "udp"),
        ];
        for (kind, value) in kinds {
            let condition = plain(kind, value).unwrap().unwrap();
            for field in condition.as_object().unwrap().keys() {
                assert_ne!(crate::rules::label(field), *field, "{kind}");
            }
        }
    }
}
