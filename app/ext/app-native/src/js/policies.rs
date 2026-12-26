//! The policy groups.

use super::in_dir;
use crate::{groups, kernel, rules, services, subscriptions};
use core_lib::groups::Choice;
use nsh_core::prelude::*;

/// Which nodes a policy group holds.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct NodeFilter {
    /// A regular expression for their names, or empty for all.
    pub pattern: String,
    /// The names of their subscriptions, or empty for all.
    pub subscriptions: Vec<String>,
    /// The countries they were found to come out in, as two letters each, or empty for all.
    pub countries: Vec<String>,
    /// The services that all have to take visitors from there, or empty for any.
    pub services: Vec<String>,
}

/// What a policy group is made of.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Policy {
    /// Its name.
    pub name: String,
    /// Who chooses the member: the `user`, or the app by `delay` or by `speed`, that of a download.
    pub choice: String,
    /// Other groups and `DIRECT`, which come before the nodes.
    pub members: Vec<String>,
    /// The nodes it holds, or `null` for none.
    pub nodes: Option<NodeFilter>,
    /// Whether its traffic only ever goes through a node, whatever the mode, or nowhere.
    pub locked: bool,
}

fn nodes(filter: NodeFilter) -> core_lib::groups::Nodes {
    core_lib::groups::Nodes {
        filter: filter.pattern.trim().to_owned(),
        subscriptions: filter.subscriptions,
        countries: filter.countries,
        services: filter.services,
    }
}

pub fn choice_name(choice: Choice) -> &'static str {
    match choice {
        Choice::User => "user",
        Choice::Delay => "delay",
        Choice::Speed => "speed",
    }
}

/// How the policy groups are made. A change is checked, and undone when the kernel refuses it.
#[module]
pub struct Policies;

#[module]
impl Policies {
    /// All groups, in their order.
    pub async fn list() -> Result<Vec<Policy>, String> {
        let policy = |g: core_lib::groups::Group| Policy {
            name: g.name,
            choice: choice_name(g.choice).into(),
            members: g.members,
            nodes: g.nodes.map(|n| NodeFilter {
                pattern: n.filter,
                subscriptions: n.subscriptions,
                countries: n.countries,
                services: n.services,
            }),
            locked: g.locked,
        };
        let groups = in_dir(|dir| Ok(core_lib::groups::list(&kernel::load_template(dir)?))).await?;
        Ok(groups.into_iter().map(policy).collect())
    }

    /// Puts one in the place of that named `old`, or adds it without `old`. Rules and groups that
    /// used the old name use the new one.
    pub async fn save(old: Option<String>, policy: Policy) -> Result<(), String> {
        let group = core_lib::groups::Group {
            name: policy.name,
            choice: match policy.choice.as_str() {
                "delay" => Choice::Delay,
                "speed" => Choice::Speed,
                _ => Choice::User,
            },
            members: policy.members,
            nodes: policy.nodes.map(nodes),
            locked: policy.locked,
        };
        in_dir(move |dir| groups::save(dir, old.as_deref(), &group)).await
    }

    /// Lets those of these names hold all nodes too, if they hold none.
    pub async fn add_nodes(names: Vec<String>) -> Result<(), String> {
        in_dir(move |dir| groups::add_nodes(dir, &names)).await
    }

    /// Removes one that nothing uses.
    pub async fn remove(name: String) -> Result<(), String> {
        in_dir(move |dir| rules::change(dir, |t| core_lib::groups::remove(t, &name))).await
    }

    /// The nodes a filter picks now.
    pub async fn preview(filter: NodeFilter) -> Result<Vec<String>, String> {
        in_dir(move |dir| {
            let places = services::places(dir);
            core_lib::groups::preview(&subscriptions::load(dir)?, &nodes(filter), &places)
        })
        .await
    }
}
