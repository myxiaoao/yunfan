//! What the user wants on some networks.

use super::in_dir;
use crate::{kernel, networks, rules};
use nsh_core::prelude::*;

/// What changes while this Mac is on a network.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Network {
    /// The hardware address of its router, which it is known by.
    pub router: String,
    /// What the user calls it.
    pub name: String,
    /// `rule`, `global` or `direct`, or empty to leave the mode.
    pub mode: String,
    /// The member the main group uses, or empty to leave it.
    pub target: String,
}

/// The networks with something of their own.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct NetworkList {
    /// The router of the network this Mac is on, when it is known.
    pub current: Option<String>,
    /// The group whose member they change.
    pub group: String,
    /// Those the user has set something for.
    pub networks: Vec<Network>,
}

/// Another mode or another way on some networks. Leaving one brings back what there was.
#[module]
pub struct Networks;

#[module]
impl Networks {
    /// All of them, and the one this Mac is on.
    pub async fn list() -> Result<NetworkList, String> {
        let network = |n: core_lib::networks::Network| Network {
            router: n.router,
            name: n.name,
            mode: n.mode,
            target: n.outbound,
        };
        in_dir(move |dir| {
            let networks = core_lib::networks::list(&kernel::load_template(dir)?);
            Ok(NetworkList {
                current: core_lib::networks::router(),
                group: networks::main_group(dir)?,
                networks: networks.into_iter().map(network).collect(),
            })
        })
        .await
    }

    /// Puts one in the place of that with the same router, or adds it. It is in use at once.
    pub async fn save(network: Network) -> Result<(), String> {
        let Network { router, name, mode, target } = network;
        let wanted = core_lib::networks::Network { router, name, mode, outbound: target };
        in_dir(move |dir| rules::change(dir, |t| core_lib::networks::save(t, &wanted))).await?;
        networks::look_again();
        Ok(())
    }

    /// Removes one; what it changed goes back.
    pub async fn remove(router: String) -> Result<(), String> {
        in_dir(move |dir| rules::change(dir, |t| core_lib::networks::remove(t, &router))).await?;
        networks::look_again();
        Ok(())
    }
}
