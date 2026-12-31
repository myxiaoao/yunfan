//! Where a connection goes, and which plain rule it meets.

use fancy_regex::Regex;
use serde_json::Value;
use std::net::IpAddr;

/// The conditions that [`Destination::meets`] knows, each of which [`crate::slots`] can put into a file: of several
/// rules in one, the kernel does not say which a connection met.
pub(crate) const KINDS: [&str; 9] = [
    "domain",
    "domain_suffix",
    "domain_keyword",
    "domain_regex",
    "ip_cidr",
    "port",
    "port_range",
    "process_name",
    "process_path_regex",
];

/// What rules look at. The kernel's log tells it line by line.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Destination {
    /// A domain, or empty.
    pub host: String,
    pub addresses: Vec<IpAddr>,
    pub port: u16,
    pub process_path: String,
    /// Where the connection comes from, as `192.0.2.1:5000`, or empty.
    pub source: String,
    pub is_udp: bool,
}

impl Destination {
    /// `host` is a domain or an address.
    pub fn new(host: &str, port: u16) -> Self {
        let mut to = Self { port, ..Self::default() };
        to.set_host(host);
        to
    }

    /// `a.example:443` or `[::1]:443`.
    pub fn from_pair(pair: &str) -> Self {
        let (host, port) = pair.rsplit_once(':').unwrap_or((pair, ""));
        Self::new(host, port.parse().unwrap_or_default())
    }

    fn set_host(&mut self, host: &str) {
        match host.trim_matches(['[', ']']).parse() {
            Ok(address) => self.addresses = vec![address],
            Err(_) => self.host = host.to_lowercase(),
        }
    }

    /// Takes in what a line of the kernel's log says about the connection it is about.
    pub fn learn(&mut self, line: &str) {
        let after = |mark: &str| line.split_once(mark).map(|(_, rest)| rest);
        let first = |rest: &str| rest.split(", ").next().unwrap_or_default().to_owned();
        if let Some(pair) = after("inbound connection to ").or(after("inbound packet connection to ")) {
            let to = Self::from_pair(pair);
            (self.host, self.addresses, self.port) = (to.host, to.addresses, to.port);
        } else if let Some(source) = after("inbound connection from ") {
            source.clone_into(&mut self.source);
        } else if let Some(source) = after("inbound packet connection from ") {
            (self.source, self.is_udp) = (source.to_owned(), true);
        } else if let Some(path) = after("found process path: ") {
            self.process_path = path.rsplit_once(", user: ").map_or(path, |(path, _)| path).to_owned();
        } else if let Some(domain) = after("found fakeip domain: ").or(after("found reverse mapped domain: ")) {
            self.set_host(domain);
        } else if let Some(domain) = after(", domain: ").filter(|_| line.contains(" sniffed ")) {
            self.set_host(&first(domain));
        } else if let Some((_, found)) = after("dns: lookup succeed for ").and_then(|rest| rest.split_once(": ")) {
            self.addresses.extend(found.split(' ').filter_map(|a| a.parse::<IpAddr>().ok()));
        }
    }

    /// Whether it meets a rule with one kind of condition.
    pub fn meets(&self, rule: &Value) -> bool {
        rule.as_object().is_some_and(|r| r.len() == 1) && self.meets_any(rule)
    }

    /// Whether it meets any condition of a rule, as in a set, where domains and addresses stand beside each other.
    pub(crate) fn meets_any(&self, rule: &Value) -> bool {
        rule.as_object().into_iter().flatten().any(|(kind, wanted)| self.meets_one(kind, wanted))
    }

    fn meets_one(&self, kind: &str, wanted: &Value) -> bool {
        let meets = |value: &Value| match value {
            Value::Number(port) => kind == "port" && port.as_u64() == Some(self.port.into()),
            Value::String(text) => self.meets_text(kind, text),
            _ => false,
        };
        wanted.as_array().map_or_else(|| meets(wanted), |all| all.iter().any(meets))
    }

    fn meets_text(&self, kind: &str, text: &str) -> bool {
        let host = self.host.as_str();
        let has_pattern = |of: &str| Regex::new(text).is_ok_and(|r| r.is_match(of).unwrap_or(false));
        match kind {
            "domain" => !host.is_empty() && host == text.to_lowercase(),
            "domain_suffix" => {
                let rest = host.strip_suffix(&text.to_lowercase());
                rest.is_some_and(|rest| rest.is_empty() || rest.ends_with('.') || text.starts_with('.'))
            }
            "domain_keyword" => !host.is_empty() && host.contains(&text.to_lowercase()),
            "domain_regex" => !host.is_empty() && has_pattern(host),
            "ip_cidr" => self.addresses.iter().any(|a| is_in(*a, text)),
            "port_range" => {
                let (from, to) = text.split_once(':').unwrap_or((text, text));
                from.parse().unwrap_or(0) <= self.port && self.port <= to.parse().unwrap_or(u16::MAX)
            }
            "process_name" => self.process_path.rsplit('/').next() == Some(text),
            "process_path_regex" => !self.process_path.is_empty() && has_pattern(&self.process_path),
            _ => false,
        }
    }
}

fn is_in(address: IpAddr, network: &str) -> bool {
    let (base, length) = network.split_once('/').unwrap_or((network, ""));
    let bits = |a: IpAddr| match a {
        IpAddr::V4(a) => (u128::from(a.to_bits()) << 96, 32),
        IpAddr::V6(a) => (a.to_bits(), 128),
    };
    let Ok(base) = base.parse::<IpAddr>() else { return false };
    if base.is_ipv4() != address.is_ipv4() {
        return false;
    }
    let ((base, all), (address, _)) = (bits(base), bits(address));
    let length: u32 = length.parse().unwrap_or(all);
    // Shifting by the whole width is no shift at all, so nothing to compare is told apart.
    length == 0 || (base ^ address) >> (128 - length.min(all)) == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn meets_rules_as_the_kernel_does() {
        let mut to = Destination::from_pair("www.A.example:443");
        to.process_path = "/Applications/We Chat.app/Contents/WeChat".into();
        let yes = [
            json!({ "domain": ["www.a.example"] }),
            json!({ "domain_suffix": ["b.example", "a.example"] }),
            json!({ "domain_suffix": ".a.example" }),
            json!({ "domain_keyword": ["w.a"] }),
            json!({ "domain_regex": [r"^www\."] }),
            json!({ "port": [80, 443] }),
            json!({ "port_range": ["400:500"] }),
            json!({ "process_name": ["WeChat"] }),
            json!({ "process_path_regex": ["(?i)we chat"] }),
        ];
        for rule in &yes {
            assert!(to.meets(rule), "{rule}");
        }
        to.addresses = vec!["192.0.2.1".parse().unwrap()];
        assert!(to.meets(&json!({ "ip_cidr": ["192.0.2.0/24"] })));
        to.addresses.clear();
        // Rules of any other kind in one file would never be told apart.
        for kind in KINDS.iter().filter(|kind| **kind != "ip_cidr") {
            assert!(yes.iter().any(|rule| rule.get(kind).is_some()), "{kind}");
        }
        let no = [
            json!({ "domain": ["a.example"] }),
            json!({ "domain_suffix": ["w.a.example"] }),
            json!({ "ip_cidr": ["0.0.0.0/0"] }),
            json!({ "port_range": ["444:500"] }),
            json!({ "process_name": ["Chat"] }),
            json!({ "port": [443], "domain": ["www.a.example"] }),
        ];
        for rule in no {
            assert!(!to.meets(&rule), "{rule}");
        }
    }

    #[test]
    fn knows_networks() {
        let is_in = |a: &str, n: &str| is_in(a.parse().unwrap(), n);
        assert!(is_in("10.1.2.3", "10.0.0.0/8") && is_in("1.2.3.4", "1.2.3.4") && is_in("1.2.3.4", "0.0.0.0/0"));
        assert!(is_in("fd7a:115c::1", "fd7a:115c::/32") && is_in("::1", "::/0"));
        assert!(!is_in("11.1.2.3", "10.0.0.0/8") && !is_in("1.2.3.4", "::/0") && !is_in("1.2.3.4", "1.2.3.5/32"));
    }

    #[test]
    fn learns_from_the_log() {
        let mut to = Destination::default();
        for line in [
            "[7 0ms] inbound/tun[tun]: inbound connection to 198.19.0.9:443",
            "[7 0ms] router: found process path: /Applications/A, B.app/B, user: me",
            "[7 0ms] router: found fakeip domain: a.example",
            "[7 1ms] router: sniffed protocol: tls, domain: www.a.example, client: chromium",
            "[7 2ms] dns: lookup succeed for www.a.example: 1.2.3.4 1.2.3.5",
        ] {
            to.learn(line);
        }
        assert_eq!((to.host.as_str(), to.port), ("www.a.example", 443));
        assert_eq!(to.process_path, "/Applications/A, B.app/B");
        assert!(to.meets(&json!({ "ip_cidr": ["1.2.3.5/32"] })));
    }
}
