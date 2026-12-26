//! Which rule an address meets. The kernel is asked, by a connection of our own: its live log names
//! the rule, and nothing has to match rule sets a second time.

use crate::api::Api;
use crate::destination::Destination;
use crate::hits;
use crate::rules;
use crate::slots::Slots;
use crate::tr;
use anyhow::{Context, Result, bail};
use serde_json::Value;
use std::io::Write;
use std::net::{Ipv6Addr, TcpStream};
use std::sync::OnceLock;
use std::time::Duration;

/// The log starts with the next line, so the connection comes a little after it is asked for. It
/// cannot wait for the answer, which an idle kernel sends with its first line.
const HEAD_START: Duration = Duration::from_millis(200);

#[derive(Debug, PartialEq)]
pub struct Found {
    /// What the rule matches, in words.
    pub condition: String,
    /// An outbound's tag, or [`rules::REJECT`].
    pub target: String,
}

#[derive(Debug, PartialEq)]
enum Outcome {
    Rule(usize),
    /// No rule took it.
    Final,
    /// It ended before that, as its name has no address and a rule wants one.
    Lost(String),
}

/// `config` is the one the kernel runs with its `slots`, and `port` its inbound for programs.
pub fn find(api: &Api, config: &Value, slots: &Slots, port: u16, text: &str) -> Result<Found> {
    let host = host(text)?;
    let local = OnceLock::new();
    let outcome = std::thread::scope(|scope| {
        // The connection stays open until this handle is dropped.
        let _connection = scope.spawn(|| -> std::io::Result<TcpStream> {
            std::thread::sleep(HEAD_START);
            let mut stream = TcpStream::connect(("127.0.0.1", port))?;
            let _ = local.set(stream.local_addr()?.port());
            write!(stream, "CONNECT {host}:443 HTTP/1.1\r\nHost: {host}:443\r\n\r\n")?;
            Ok(stream)
        });
        let mut seen = vec![];
        for line in api.log().ok()? {
            seen.push(line);
            if let Some((outcome, to)) = local.get().and_then(|port| outcome(&seen, *port)) {
                return Some((outcome, to));
            }
        }
        None
    });
    match outcome.context(tr!("内核没有回应，请重试", "The kernel did not answer. Try again"))? {
        (Outcome::Lost(why), _) => {
            bail!(tr!(
                "查不到 {host} 的 IP，后面的规则没法匹配：{why}",
                "{host} has no IP that the rules after that could match: {why}"
            ))
        }
        (Outcome::Final, _) => Ok(Found {
            condition: rules::others(),
            target: config["route"]["final"]
                .as_str()
                .context(tr!("配置缺少 route.final", "The config has no route.final"))?
                .into(),
        }),
        (Outcome::Rule(index), to) => {
            let rule = &config["route"]["rules"][index];
            let target = rules::target(rule).context(tr!("规则已变化，请重试", "The rules have changed. Try again"))?;
            let own =
                slots.behind(rule, &to).context(tr!("规则已变化，请重试", "The rules have changed. Try again"))?;
            Ok(Found { condition: rules::describe(own), target })
        }
    }
}

/// What became of the connection from `port`, and where it goes.
fn outcome(lines: &[String], port: u16) -> Option<(Outcome, Destination)> {
    let from = format!("inbound connection from 127.0.0.1:{port}");
    let first = lines.iter().position(|l| l.ends_with(&from))?;
    let id = format!("{} ", lines[first].split(' ').next()?);
    let mut to = Destination::default();
    let outcome = lines[first..].iter().filter(|l| l.starts_with(&id)).find_map(|line| {
        if line.contains("] outbound/") {
            return Some(Outcome::Final);
        }
        if let Some((_, why)) = line.split_once("dns: lookup failed for ") {
            return Some(Outcome::Lost(why.split_once(": ").map_or(why, |(_, why)| why).to_owned()));
        }
        to.learn(line);
        hits::met(line).map(Outcome::Rule)
    })?;
    Some((outcome, to))
}

fn host(text: &str) -> Result<String> {
    let text = text.trim();
    if let Ok(address) = text.trim_matches(['[', ']']).parse::<Ipv6Addr>() {
        return Ok(format!("[{address}]"));
    }
    let host = rules::domain(text);
    if host.is_empty() || host.contains(|c: char| c.is_whitespace() || c.is_control()) {
        bail!(tr!("请填写网址、域名或 IP", "Enter a URL, a domain or an IP"));
    }
    Ok(host.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(rest: &[&str]) -> Vec<String> {
        let mut lines = vec![
            "[1 0ms] inbound/mixed[mixed]: inbound connection from 127.0.0.1:4000",
            "[2 0ms] inbound/mixed[mixed]: inbound connection from 127.0.0.1:400",
            "[1 1ms] router: match[9] port=443 => route(OTHER)",
            "[2 1ms] router: match[0] => sniff",
        ];
        lines.extend(rest);
        lines.into_iter().map(String::from).collect()
    }

    #[test]
    fn follows_one_connection() {
        let outcome = |lines: &[String], port: u16| outcome(lines, port).map(|(outcome, _)| outcome);
        assert_eq!(outcome(&lines(&[]), 400), None);
        assert_eq!(outcome(&lines(&[]), 40), None);
        assert_eq!(
            outcome(&lines(&["[2 3ms] router: match[12] rule_set=cn => route(DIRECT)"]), 400),
            Some(Outcome::Rule(12))
        );
        assert_eq!(
            outcome(&lines(&["[2 3ms] router: match[7] domain_regex=a=> => reject(drop)"]), 400),
            Some(Outcome::Rule(7))
        );
        let resolved =
            ["[2 3ms] router: match[8] => resolve", "[2 4ms] outbound/direct[DIRECT]: outbound connection to a:443"];
        assert_eq!(outcome(&lines(&resolved), 400), Some(Outcome::Final));
    }

    #[test]
    fn takes_addresses_as_they_are_pasted() {
        assert_eq!(host(" https://a.example:8443/x ").unwrap(), "a.example");
        assert_eq!(host("::1").unwrap(), "[::1]");
        assert_eq!(host("1.1.1.1").unwrap(), "1.1.1.1");
        assert!(host("a b").is_err());
        assert!(host("a\r\nb").is_err());
        assert!(host(" ").is_err());
    }
}
