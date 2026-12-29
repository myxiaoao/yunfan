//! The configs of other programs.

use super::in_dir;
use super::policies::choice_name;
use crate::import;
use core_lib::import::{NewGroup, Report};
use nsh_core::prelude::*;

/// Something that was left out.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct LeftOut {
    /// What it was, in the words of the file.
    pub what: String,
    /// Why.
    pub why: String,
}

/// A policy group that comes in.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct ImportedGroup {
    pub name: String,
    /// How it chooses, as in `Policy`.
    pub choice: String,
    /// What it holds, in the words of the file.
    pub members: Vec<String>,
}

/// A rule that comes in.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct ImportedRule {
    /// What it matches, in words.
    pub what: String,
    /// Where that goes.
    pub target: String,
}

/// What a config adds to what there is.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct ImportReport {
    /// The name of its nodes.
    pub name: String,
    /// The name of its group of rules.
    pub rule_group: String,
    /// How many nodes it adds.
    pub nodes: u32,
    /// Whether a subscription keeps them up to date.
    pub follows: bool,
    /// Where it sends what no rule takes, when the user can have that too.
    pub rest: Option<String>,
    /// The names of new subscriptions.
    pub subscriptions: Vec<String>,
    /// The new policy groups.
    pub groups: Vec<ImportedGroup>,
    /// The names of new rule sets, which are to be downloaded.
    pub sets: Vec<String>,
    /// How many rules it adds.
    pub rules: u32,
    /// Those rules, in their order.
    pub rule_list: Vec<ImportedRule>,
    /// How many of its rules are there already.
    pub known: u32,
    /// Whether its rules take the place of those of an earlier import.
    pub replaces: bool,
    /// Whether rules that are there are matched in another order after it.
    pub reorders: bool,
    /// Whether a group picks its nodes by the names they have now.
    pub picks_by_name: bool,
    /// What is left out.
    pub skipped: Vec<LeftOut>,
}

fn group(g: NewGroup) -> ImportedGroup {
    ImportedGroup { name: g.name, choice: choice_name(g.choice).into(), members: g.members }
}

fn report(r: Report) -> ImportReport {
    ImportReport {
        name: r.name,
        rule_group: r.rule_group,
        nodes: r.nodes as u32,
        follows: r.follows,
        rest: r.rest,
        subscriptions: r.subscriptions,
        groups: r.groups.into_iter().map(group).collect(),
        sets: r.sets,
        rules: r.rules as u32,
        rule_list: r.rule_list.into_iter().map(|r| ImportedRule { what: r.what, target: r.target }).collect(),
        known: r.known as u32,
        replaces: r.replaces,
        reorders: r.reorders,
        picks_by_name: r.picks_by_name,
        skipped: r.skipped.into_iter().map(|s| LeftOut { what: s.what, why: s.why }).collect(),
    }
}

/// Brings in configs of Clash, mihomo and Surge, and Surge modules. They are added to what there is.
#[module]
pub struct Imports;

#[module]
impl Imports {
    /// What a file or an address would add. Nothing changes yet.
    pub async fn look(from: String) -> Result<ImportReport, String> {
        in_dir(move |dir| import::look(dir, &from)).await.map(report)
    }

    /// The same for the rules and groups that came along with a subscription.
    pub async fn look_into(id: String) -> Result<ImportReport, String> {
        in_dir(move |dir| import::look_into(dir, &id)).await.map(report)
    }

    /// The same for the rules that come with the app.
    pub async fn look_at_shipped() -> Result<ImportReport, String> {
        in_dir(import::look_at_shipped).await.map(report)
    }

    /// Adds what was looked at last. A backup is kept, and all is undone when the kernel refuses it.
    /// With `takes_rest`, what no rule takes goes to `rest` of the report.
    pub async fn add(takes_rest: bool) -> Result<ImportReport, String> {
        in_dir(move |dir| import::bring_in(dir, takes_rest)).await.map(report)
    }
}
