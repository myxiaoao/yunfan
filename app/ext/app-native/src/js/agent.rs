//! What other programs may do with the app, and what the nodes' exits are good for.

use super::{in_dir, run};
use crate::{agent, services};
use core_lib::services::Answer;
use nsh_core::prelude::*;

/// Changes of the rules that an AI tool wants, for the user to decide on.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Proposal {
    /// Names it for `decide`.
    pub id: f64,
    /// Why, in the words of the tool.
    pub reason: String,
    /// The changes in the app's own words.
    pub changes: Vec<String>,
    /// Whether all connections end for them.
    pub closes_connections: bool,
}

/// Lets the command line and AI tools ask the app, as far as `Settings.setAgent` allows.
#[module]
pub struct Agent;

#[module]
impl Agent {
    /// Listens until the app ends.
    pub async fn listen() -> Result<(), String> {
        in_dir(agent::listen).await
    }

    /// What was changed for others since the last call, in words.
    pub async fn done() -> Result<Vec<String>, String> {
        run(agent::done).await
    }

    /// What waits for the user, or `null`.
    pub async fn proposal() -> Result<Option<Proposal>, String> {
        let one =
            |(id, reason, changes, closes_connections)| Proposal { id: id as f64, reason, changes, closes_connections };
        Ok(run(agent::waiting).await?.map(one))
    }

    /// Makes the changes of the one with this `id`, or turns them down.
    pub async fn decide(id: f64, agrees: bool) -> Result<(), String> {
        in_dir(move |dir| agent::decide(dir, id as u64, agrees)).await
    }

    /// Takes the last changes back that were made so.
    pub async fn undo() -> Result<(), String> {
        in_dir(agent::undo).await
    }

    /// Puts the command line into `~/.local/bin`, and gives its path there.
    pub async fn install() -> Result<String, String> {
        in_dir(|_| Ok(agent::install()?.display().to_string())).await
    }
}

/// Where a node comes out, and which services take visitors from there.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Exit {
    /// Its name among the members of the groups.
    pub node: String,
    /// Empty when the node did not answer.
    pub ip: String,
    /// Two letters, or empty.
    pub country: String,
    /// In English, or empty.
    pub city: String,
    /// The services that take visitors from there.
    pub works: Vec<String>,
    /// Those that refuse them.
    pub refused: Vec<String>,
    /// Those that gave no clear answer.
    pub unknown: Vec<String>,
    /// Unix milliseconds of the check.
    pub at: f64,
}

/// The exits of the nodes.
#[module]
pub struct Exits;

#[module]
impl Exits {
    /// What was found last, by a check that may still run.
    pub async fn list() -> Result<Vec<Exit>, String> {
        let exit = |(node, found): (String, core_lib::services::Found)| {
            let with = |wanted| {
                let named = found.services.iter().filter(|(_, answer)| **answer == wanted);
                named.map(|(name, _)| name.clone()).collect()
            };
            let (works, refused, unknown) = (with(Answer::Works), with(Answer::Refused), with(Answer::Unknown));
            Exit {
                node,
                ip: found.ip,
                country: found.country,
                city: found.city,
                works,
                refused,
                unknown,
                at: found.at as f64 * 1000.0,
            }
        };
        Ok(in_dir(|dir| Ok(services::found(dir))).await?.into_iter().map(exit).collect())
    }

    /// Checks all nodes; resolves once it is through with them.
    pub async fn check() -> Result<(), String> {
        in_dir(services::check).await
    }
}
