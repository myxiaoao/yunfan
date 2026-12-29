//! The local ports with a way of their own.

use super::in_dir;
use crate::{agent, kernel, relays, rules, subscriptions};
use anyhow::Context as _;
use core_lib::lan::Login;
use core_lib::tr;
use core_lib::{groups, ports};
use nsh_core::prelude::*;
use std::collections::HashMap;

/// A rule of one port alone.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct PortRule {
    /// What it matches, as the `kind` of a `Condition`.
    pub kind: String,
    /// The value that goes with the kind.
    pub value: String,
    /// A group, a node, `DIRECT` or `REJECT`.
    pub target: String,
}

/// A local port with a way of its own.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Port {
    /// Its number.
    pub port: u32,
    /// A group, a node or `DIRECT`, by the name it has in the groups. Empty leaves what its own rules do not
    /// match to the user's other rules.
    pub target: String,
    /// Its own rules, first match first.
    pub rules: Vec<PortRule>,
    /// What it is for.
    pub note: String,
    /// The name it asks for, or empty when it lets all in. The password stays here.
    pub user: String,
    /// The most it downloads, in megabits a second; 0 for no limit.
    pub down: f64,
    /// The most it uploads.
    pub up: f64,
    /// The one address it leads to, as `host:port`, or empty for a proxy.
    pub to: String,
    /// Whether another program has the port, so nobody gets through. Only told of one with a limit: the
    /// kernel does not start without the others.
    pub taken: bool,
}

/// More ports for programs to connect to. A change is checked, and undone when the kernel refuses it.
#[module]
pub struct Ports;

#[module]
impl Ports {
    /// All of them, in their order.
    pub async fn list() -> Result<Vec<Port>, String> {
        let rule = |r: &serde_json::Value| {
            core_lib::rules::parts_of(r).map(|(kind, value, target)| PortRule { kind, value, target })
        };
        let taken = relays::taken();
        let port = |p: ports::Port| Port {
            taken: taken.contains(&p.port),
            port: p.port.into(),
            rules: p.rules.iter().filter_map(rule).collect(),
            target: p.outbound,
            note: p.note,
            to: p.to.unwrap_or_default(),
            down: p.limit.down,
            up: p.limit.up,
            user: p.login.map(|l| l.user).unwrap_or_default(),
        };
        let ports = in_dir(|dir| Ok(ports::list(&kernel::load_template(dir)?))).await?;
        Ok(ports.into_iter().map(port).collect())
    }

    /// What one can lead to: the direct way, the groups, then the nodes.
    pub async fn targets() -> Result<Vec<String>, String> {
        in_dir(|dir| {
            let mut targets = groups::choices(&kernel::load_template(dir)?);
            targets.extend(groups::preview(&subscriptions::load(dir)?, &groups::Nodes::default(), &HashMap::new())?);
            Ok(targets)
        })
        .await
    }

    /// Puts one in the place of that numbered `old`, or adds it without `old`. An empty password keeps the
    /// one there is.
    pub async fn save(old: Option<u32>, port: Port, password: String) -> Result<(), String> {
        in_dir(move |dir| {
            let number = u16::try_from(port.port)
                .ok()
                .context(tr!("端口应在 1024 到 65535 之间", "The port must be between 1024 and 65535"))?;
            kernel::check_port(dir, number)?;
            rules::change(dir, |t| {
                let own = port.rules.iter().map(|r| core_lib::rules::make(t, &r.kind, &r.value, &r.target));
                let rules = own.collect::<anyhow::Result<_>>()?;
                let old = old.and_then(|o| u16::try_from(o).ok());
                let before = ports::list(t).into_iter().find(|p| Some(p.port) == old).and_then(|p| p.login);
                let login = Login::new(&port.user, &password, before)?;
                let wanted = ports::Port {
                    port: number,
                    outbound: port.target,
                    rules,
                    note: port.note,
                    login,
                    to: Some(port.to),
                    limit: ports::Limit { down: port.down, up: port.up },
                    inner: None,
                };
                ports::save(t, old, &wanted)
            })
        })
        .await
    }

    /// Shows the extension that keeps a browser profile on one, in the Finder.
    pub async fn show_extension() -> Result<(), String> {
        in_dir(|_| agent::show_extension()).await
    }

    /// Closes one.
    pub async fn remove(port: u32) -> Result<(), String> {
        in_dir(move |dir| rules::change(dir, |t| ports::remove(t, u16::try_from(port)?))).await
    }
}
