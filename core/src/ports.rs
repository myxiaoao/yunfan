//! Local ports with a way of their own: what comes in on one goes through one group or node, whatever
//! the rules and the mode say. The template keeps them under a key of the app's own.

use crate::config::{self, tag_prefix};
use crate::groups;
use crate::options;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const KEY: &str = "ports";
/// What the tags of their inbounds begin with, before the number.
pub(crate) const MARK: &str = "port-";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Port {
    pub port: u16,
    /// A group, a node or the direct way, by its tag.
    pub outbound: String,
    /// What it is for.
    #[serde(default)]
    pub note: String,
}

pub fn list(template: &Value) -> Vec<Port> {
    let all = template[KEY].as_array().into_iter().flatten();
    all.filter_map(|p| Port::deserialize(p).ok()).collect()
}

/// Puts `port` in the place of the one numbered `old`, or after all others without it.
pub fn save(template: &mut Value, old: Option<u16>, port: &Port) -> Result<()> {
    options::check_port(port.port)?;
    if options::port(template) == Some(port.port) {
        bail!("{} 已经是代理端口", port.port);
    }
    let mut all = list(template);
    if old != Some(port.port) && all.iter().any(|p| p.port == port.port) {
        bail!("已经有端口 {}", port.port);
    }
    if port.outbound.is_empty() {
        bail!("请选择线路");
    }
    let port = Port { note: port.note.trim().to_owned(), ..port.clone() };
    match old {
        Some(old) => *all.iter_mut().find(|p| p.port == old).context("没有这个端口")? = port,
        None => all.push(port),
    }
    write(template, &all)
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
    for port in template[KEY].as_array_mut().into_iter().flatten() {
        if let Some(node) = port["outbound"].as_str().and_then(|o| o.strip_prefix(&old)) {
            port["outbound"] = json!(format!("{new}{node}"));
            any = true;
        }
    }
    any
}

/// Opens the ports in a config that has all its outbounds. A way that is gone takes no traffic:
/// another in its place would be one the user did not choose.
pub(crate) fn open(config: &mut Value) -> Result<()> {
    let ports = list(config);
    config.as_object_mut().context("模板格式错误")?.shift_remove(KEY);
    if ports.is_empty() {
        return Ok(());
    }
    let known = groups::choices(config);
    let tag = |p: &Port| format!("{MARK}{}", p.port);
    let mut rules: Vec<Value> = ports
        .iter()
        .map(|p| match known.contains(&p.outbound) {
            true => json!({ "inbound": [tag(p)], "action": "route", "outbound": p.outbound }),
            false => json!({ "inbound": [tag(p)], "action": "reject" }),
        })
        .collect();
    let mut inbounds = config["inbounds"].as_array().cloned().unwrap_or_default();
    inbounds.extend(
        ports.iter().map(|p| json!({ "type": "mixed", "tag": tag(p), "listen": config::LOCAL, "listen_port": p.port })),
    );
    config["inbounds"] = Value::Array(inbounds);
    // Before all others, also those of the modes.
    rules.extend(config["route"]["rules"].as_array().cloned().unwrap_or_default());
    config["route"]["rules"] = Value::Array(rules);
    Ok(())
}

fn write(template: &mut Value, ports: &[Port]) -> Result<()> {
    let template = template.as_object_mut().context("模板格式错误")?;
    match ports.is_empty() {
        true => drop(template.shift_remove(KEY)),
        false => drop(template.insert(KEY.into(), json!(ports))),
    }
    Ok(())
}
