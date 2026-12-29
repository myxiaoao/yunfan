//! Takes over the config of another program: a Clash or Surge one, or a Surge module.
//!
//! It is added to what the user has and changes none of it: their own rules come first, and a group,
//! a subscription or a set that is there already is used as it is. The rules come as one group, so
//! they can be told from the others. Each says where it came from, and bringing the same config in again
//! replaces those and no others. So do the nodes of the groups that pick them by name. Only where the
//! rest goes can follow the file, when the user wants that.

mod clash;
pub(crate) mod list;
mod merge;
mod rule;
mod shipped;
mod surge;

pub use merge::{NewGroup, NewRule, Report, Wish, drop_sets, merge};
pub(crate) use rule::readable;
pub use rule::rest_stays;
pub use shipped::bring_back;
pub(crate) use surge::is_surge;

use crate::groups::Choice;
use crate::parse::Node;
use crate::tr;
use anyhow::{Result, bail};
use serde_json::Value;
use std::collections::HashMap;

/// What was left out, and why.
#[derive(Debug, Clone, PartialEq)]
pub struct Skipped {
    pub what: String,
    pub why: String,
}

/// What a file has, in its own names.
#[derive(Debug, Default)]
pub struct Draft {
    /// What it calls itself.
    pub name: Option<String>,
    nodes: Vec<Node>,
    /// Subscriptions by their names there, with their addresses.
    providers: Vec<(String, String)>,
    groups: Vec<Group>,
    /// The name for each set of rules, by its address. Until they are merged, rules name the address.
    sets: Vec<(String, String)>,
    rules: Vec<Rule>,
    /// Where it sends what no rule takes.
    rest: Option<String>,
    /// What another name stands for, such as a node that is only the direct way.
    aliases: HashMap<String, String>,
    /// Whether it is made to be added to any config, whose names it cannot know.
    is_module: bool,
    skipped: Vec<Skipped>,
}

#[derive(Debug)]
struct Group {
    name: String,
    choice: Choice,
    /// Nodes, groups and the direct way.
    members: Vec<String>,
    /// The subscriptions whose nodes it holds.
    providers: Vec<String>,
    /// Whether it holds every node there is.
    all: bool,
    filter: String,
}

#[derive(Debug)]
struct Rule {
    /// As the kernel has it, without where it leads.
    condition: Value,
    policy: String,
}

impl Draft {
    fn skip(&mut self, what: impl Into<String>, why: impl Into<String>) {
        self.skipped.push(Skipped { what: what.into(), why: why.into() });
    }
}

pub fn read(text: &str) -> Result<Draft> {
    let text = text.trim_start_matches('\u{feff}');
    let draft = if surge::is_surge(text) { surge::read(text) } else { clash::read(text)? };
    if draft.nodes.is_empty() && draft.providers.is_empty() && draft.groups.is_empty() && draft.rules.is_empty() {
        bail!(tr!("没有找到可以导入的节点、策略组或规则", "No nodes, policy groups or rules to import were found"));
    }
    Ok(draft)
}
