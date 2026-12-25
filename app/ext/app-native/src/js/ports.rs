//! The local ports with a way of their own.

use super::in_dir;
use crate::{agent, kernel, rules, subscriptions};
use anyhow::Context as _;
use core_lib::{groups, ports};
use nsh_core::prelude::*;
use std::collections::HashMap;

/// A local port whose traffic all goes one way.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Port {
    /// Its number.
    pub port: u32,
    /// A group, a node or `DIRECT`, by the name it has in the groups.
    pub target: String,
    /// What it is for.
    pub note: String,
}

/// More ports for programs to connect to. A change is checked, and undone when the kernel refuses it.
#[module]
pub struct Ports;

#[module]
impl Ports {
    /// All of them, in their order.
    pub async fn list() -> Result<Vec<Port>, String> {
        let port = |p: ports::Port| Port { port: p.port.into(), target: p.outbound, note: p.note };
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

    /// Puts one in the place of that numbered `old`, or adds it without `old`.
    pub async fn save(old: Option<u32>, port: Port) -> Result<(), String> {
        in_dir(move |dir| {
            let number = u16::try_from(port.port).ok().context("端口应在 1024 到 65535 之间")?;
            let wanted = ports::Port { port: number, outbound: port.target, note: port.note };
            kernel::check_port(dir, number)?;
            rules::change(dir, |t| ports::save(t, old.and_then(|o| o.try_into().ok()), &wanted))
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
