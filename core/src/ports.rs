//! Local ports with a way of their own: what comes in on one goes by the port's own rules, and then
//! through one group or node, whatever the user's other rules and the mode say. The template keeps them
//! under a key of the app's own.

use crate::config::{self, tag_prefix};
use crate::groups;
use crate::lan::Login;
use crate::options;
use crate::relay::Limits;
use crate::rules::{self, REJECT};
use crate::tr;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::net::{IpAddr, Ipv6Addr};

const KEY: &str = "ports";
/// What a limit can be, in megabits a second.
const LEAST: f64 = 0.1;
const MOST: f64 = 10_000.0;
/// What the tags of their inbounds begin with, before the number.
pub(crate) const MARK: &str = "port-";
/// What the tag of one that is only for UDP ends with.
pub(crate) const UDP: &str = "-udp";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Port {
    pub port: u16,
    /// A group, a node or the direct way, by its tag. Empty for a port with rules of its own that leaves
    /// the rest to the user's other rules.
    pub outbound: String,
    /// As the template has rules, the first match first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<Value>,
    /// What it is for.
    #[serde(default)]
    pub note: String,
    /// What it asks for; `None` lets every program of this Mac in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub login: Option<Login>,
    /// The most that goes through it, in megabits a second.
    #[serde(default, skip_serializing_if = "Limit::is_none")]
    pub limit: Limit,
    /// The one address it leads to, as `db.example.com:5432`, for programs that know no proxy: what connects to
    /// the port is connected to that. Without it the port is a proxy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// Where the kernel listens while a [`Relay`] has the port. It is not kept.
    ///
    /// [`Relay`]: crate::relay::Relay
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inner: Option<u16>,
}

/// Megabits a second for all connections together; 0 for no limit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Limit {
    #[serde(default)]
    pub down: f64,
    #[serde(default)]
    pub up: f64,
}

impl Limit {
    pub fn is_none(&self) -> bool {
        *self == Self::default()
    }

    fn check(&self) -> Result<()> {
        let is_right = |rate: f64| rate == 0.0 || (LEAST..=MOST).contains(&rate);
        if !is_right(self.down) || !is_right(self.up) {
            bail!(tr!(
                "限速应在 {LEAST} 到 {MOST} Mbps 之间，0 或留空为不限",
                "The limit must be between {LEAST} and {MOST} Mbps; 0 or empty means none"
            ));
        }
        Ok(())
    }

    pub fn bytes(&self) -> Limits {
        let bytes = |rate: f64| (rate * 1_000_000.0 / 8.0) as u64;
        Limits { down: bytes(self.down), up: bytes(self.up) }
    }
}

/// Has the kernel listen elsewhere for the ports with a limit: `inner` gives where.
pub fn step_back(template: &mut Value, mut inner: impl FnMut(u16) -> Result<u16>) -> Result<()> {
    let mut all = list(template);
    for port in all.iter_mut().filter(|p| !p.limit.is_none()) {
        port.inner = Some(inner(port.port)?);
    }
    write(template, &all)
}

pub fn list(template: &Value) -> Vec<Port> {
    let all = template[KEY].as_array().into_iter().flatten();
    all.filter_map(|p| Port::deserialize(p).ok()).collect()
}

/// Puts `port` in the place of the one numbered `old`, or after all others without it.
pub fn save(template: &mut Value, old: Option<u16>, port: &Port) -> Result<()> {
    options::check_port(port.port)?;
    if options::port(template) == Some(port.port) {
        bail!(tr!("{} 已经是代理端口", "{} already is the proxy port", port.port));
    }
    let mut all = list(template);
    if old != Some(port.port) && all.iter().any(|p| p.port == port.port) {
        bail!(tr!("已经有端口 {}", "There already is a port {}", port.port));
    }
    if port.outbound.is_empty() && port.rules.is_empty() {
        bail!(tr!("请选择线路，或者添加这个端口自己的规则", "Choose a route, or add rules for this port"));
    }
    port.limit.check()?;
    let to = port.to.as_deref().map(str::trim).filter(|to| !to.is_empty());
    if let Some(to) = to {
        let (host, at) = address(to)?;
        if port.outbound.is_empty() || !port.rules.is_empty() || port.login.is_some() {
            bail!(tr!(
                "转发到固定地址的端口要选择线路，不能有自己的规则和密码",
                "A port that forwards to one address needs a route, and can have no rules or password of its own"
            ));
        }
        if at == port.port && (host == "localhost" || host.parse().is_ok_and(|ip: IpAddr| ip.is_loopback())) {
            bail!(tr!("不能转发到这个端口自己", "The port cannot forward to itself"));
        }
    }
    let to = to.map(str::to_owned);
    let port = Port { note: port.note.trim().to_owned(), inner: None, to, ..port.clone() };
    match old {
        Some(old) => *all.iter_mut().find(|p| p.port == old).context(tr!("没有这个端口", "No such port"))? = port,
        None => all.push(port),
    }
    write(template, &all)
}

/// The host and the port in `host:port`, where an IPv6 address has brackets.
fn address(text: &str) -> Result<(&str, u16)> {
    let is_host = |host: &str| match host.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
        Some(ip) => ip.parse::<Ipv6Addr>().is_ok(),
        None => !host.is_empty() && !host.contains(|c: char| c.is_whitespace() || "/@:[]".contains(c)),
    };
    let parts = text.rsplit_once(':').filter(|(host, _)| is_host(host));
    let parts = parts.and_then(|(host, port)| Some((host, port.parse().ok().filter(|port| *port > 0)?)));
    let (host, port) = parts.context(tr!(
        "转发的地址应写成“主机:端口”，例如 db.example.com:5432",
        "Write the address to forward to as host:port, such as db.example.com:5432"
    ))?;
    Ok((host.trim_matches(['[', ']']), port))
}

pub fn remove(template: &mut Value, port: u16) -> Result<()> {
    let mut all = list(template);
    all.retain(|p| p.port != port);
    write(template, &all)
}

/// Follows a subscription's new name; whether a port led to one of its nodes.
pub(crate) fn rename_subscription(template: &mut Value, old: &str, new: &str) -> bool {
    let (old, new) = (tag_prefix(old), tag_prefix(new));
    let mut any = false;
    for port in template.get_mut(KEY).and_then(Value::as_array_mut).into_iter().flatten() {
        any |= rename_node(port, &old, &new);
        for rule in port.get_mut("rules").and_then(Value::as_array_mut).into_iter().flatten() {
            any |= rename_node(rule, &old, &new);
        }
    }
    any
}

pub(crate) fn rename_node(way: &mut Value, old: &str, new: &str) -> bool {
    let node = way["outbound"].as_str().and_then(|o| o.strip_prefix(old)).map(|node| format!("{new}{node}"));
    node.map(|node| way["outbound"] = json!(node)).is_some()
}

impl Port {
    /// Whether anything of it leads to `outbound`.
    pub(crate) fn uses(&self, outbound: &str) -> bool {
        self.outbound == outbound || self.rules.iter().any(|r| r["outbound"] == outbound)
    }

    fn tag(&self) -> String {
        format!("{MARK}{}", self.port)
    }

    /// Whether what comes in over UDP has an inbound of its own. A proxy tells its programs where to send that.
    fn is_split(&self) -> bool {
        self.inner.is_some() && self.to.is_some()
    }

    fn udp_tag(&self) -> String {
        format!("{}{UDP}", self.tag())
    }

    /// Its rules in the config, and what takes the rest.
    fn steps(&self, known: &[String]) -> Vec<Value> {
        let inbound = json!([self.tag()]);
        let mut steps = vec![];
        // Before all else, so a program that looks names up by itself has not told of any yet.
        let names = |rule: &Value| {
            rule.as_object().is_some_and(|r| r.keys().any(|k| k.starts_with("domain") || k == "rule_set"))
        };
        if self.rules.iter().any(names) {
            steps.push(json!({ "inbound": inbound, "action": "sniff" }));
        }
        let mut is_resolved = false;
        for rule in &self.rules {
            // A name matches no network until it is looked up.
            if rule.get("ip_cidr").is_some() && !is_resolved {
                steps.push(json!({ "inbound": inbound, "action": "resolve" }));
                is_resolved = true;
            }
            let mut step = rule.clone();
            step["inbound"] = inbound.clone();
            steps.push(step);
        }
        if !self.outbound.is_empty() {
            steps.push(json!({ "inbound": inbound, "action": "route", "outbound": self.outbound }));
            if self.is_split() {
                steps.push(json!({ "inbound": [self.udp_tag()], "action": "route", "outbound": self.outbound }));
            }
        }
        for step in &mut steps {
            let is_gone = step["outbound"].as_str().is_some_and(|o| !known.iter().any(|k| k == o));
            if is_gone {
                rules::set(step, REJECT);
            }
        }
        steps
    }
}

/// Opens the ports in a config that has all its outbounds. A way that is gone takes no traffic:
/// another in its place would be one the user did not choose.
pub(crate) fn open(config: &mut Value) -> Result<()> {
    let ports = list(config);
    config.as_object_mut().context(tr!("模板格式错误", "The template is damaged"))?.shift_remove(KEY);
    if ports.is_empty() {
        return Ok(());
    }
    let known = groups::choices(config);
    let rules: Vec<Value> = ports.iter().flat_map(|p| p.steps(&known)).collect();
    let inbound = |p: &Port| {
        let mut inbound = json!({ "type": "mixed", "tag": p.tag(), "listen": config::LOCAL, "listen_port": p.inner.unwrap_or(p.port) });
        if let Some(login) = &p.login {
            inbound["users"] = login.users();
        }
        if let Some((host, port)) = p.to.as_deref().and_then(|to| address(to).ok()) {
            inbound["type"] = json!("direct");
            inbound["override_address"] = json!(host);
            inbound["override_port"] = json!(port);
        }
        inbound
    };
    let mut inbounds = config["inbounds"].as_array().cloned().unwrap_or_default();
    for port in &ports {
        let first = inbound(port);
        // The relay only has the TCP of the port.
        if port.is_split() {
            let mut udp = first.clone();
            (udp["tag"], udp["listen_port"], udp["network"]) = (json!(port.udp_tag()), json!(port.port), json!("udp"));
            inbounds.push(udp);
        }
        inbounds.push(first);
    }
    config["inbounds"] = Value::Array(inbounds);
    config::put_first(config, rules);
    Ok(())
}

fn write(template: &mut Value, ports: &[Port]) -> Result<()> {
    let template = template.as_object_mut().context(tr!("模板格式错误", "The template is damaged"))?;
    match ports.is_empty() {
        true => drop(template.shift_remove(KEY)),
        false => drop(template.insert(KEY.into(), json!(ports))),
    }
    Ok(())
}
