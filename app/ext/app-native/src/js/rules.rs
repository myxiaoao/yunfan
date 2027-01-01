//! The routing rules, and the rule sets they name.

use super::in_dir;
use crate::{kernel, records, rule_sets, rules, settings};
use nsh_core::prelude::*;
use serde_json::Value;
use std::path::Path;

/// Changes the rules, and gives what the change says.
fn change(dir: &Path, f: impl FnOnce(&mut Value) -> anyhow::Result<String>) -> anyhow::Result<String> {
    let mut said = String::new();
    rules::change(dir, |t| f(t).map(|what| said = what))?;
    Ok(said)
}

/// A routing rule.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Rule {
    /// Names it for a change, while the rules stay as they were listed.
    pub key: String,
    /// The kind of what it matches, in a word.
    pub label: String,
    /// What it matches; empty for the last rule, which takes the rest.
    pub value: String,
    /// A group, `DIRECT` or `REJECT`.
    pub target: String,
    /// What the user wrote about it, or empty.
    pub note: String,
    /// The group of rules it is shown in, or empty.
    pub group: String,
    /// The connections that met it since `Rules.hitsSince`.
    pub hits: f64,
    /// Unix milliseconds of the last one, or `null` without any.
    pub last_hit: Option<f64>,
    /// What `edit` can change besides the note, or `null` for a rule with more to it.
    pub simple: Option<Condition>,
    /// Unix milliseconds at which it ends; `null` for one that stays.
    pub until: Option<f64>,
    /// Whether it counts, as long as its group does.
    pub on: bool,
}

/// Rules shown together under a title.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct RuleGroup {
    /// Its title, which no other group has.
    pub name: String,
    /// What the user wrote about it, or empty.
    pub detail: String,
    /// Whether its rules count.
    pub on: bool,
}

/// What a plain rule matches.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Condition {
    /// `domain_suffix`, `domain`, `domain_keyword`, `process_name`, `ip_cidr`, `port` or `rule_set`.
    pub kind: String,
    /// The domain, the program or `A.app` for all that is in an app, the network, the port or range of ports, or the name of the set.
    pub value: String,
}

/// Where a set is downloaded from.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct SetSource {
    /// What it is called when it is new.
    pub name: String,
    /// Its address.
    pub url: String,
}

/// Where an address goes.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Way {
    /// What the rule it met matches, in words.
    pub condition: String,
    /// The rule's target, then what that leads to, down to the node.
    pub path: Vec<String>,
}

/// A rule that never takes anything.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Covered {
    /// That of the rule.
    pub key: String,
    /// The rules before it that take its traffic, in words.
    pub by: Vec<String>,
}

/// The rules, first match first. A change is checked, and undone when the kernel refuses it.
#[module]
pub struct Rules;

#[module]
impl Rules {
    /// All that send traffic somewhere.
    pub async fn list() -> Result<Vec<Rule>, String> {
        let rules = in_dir(|dir| {
            let rules = core_lib::rules::list(&kernel::load_template(dir)?);
            let hit = |r: core_lib::rules::Rule| (records::with(dir, |all| all.hits.of(&r.condition)), r);
            Ok(rules.into_iter().map(hit).collect::<Vec<_>>())
        })
        .await?;
        let simple = |s: Option<(String, String)>| s.map(|(kind, value)| Condition { kind, value });
        let rule = |(hit, r): (core_lib::hits::Hit, core_lib::rules::Rule)| Rule {
            hits: hit.count as f64,
            last_hit: (hit.count > 0).then_some(hit.last as f64 * 1000.0),
            key: r.key,
            label: r.label,
            value: r.value,
            target: r.target,
            note: r.note,
            group: r.group,
            until: r.until.map(|t| t as f64 * 1000.0),
            on: r.on,
            simple: simple(r.simple),
        };
        Ok(rules.into_iter().map(rule).collect())
    }

    /// Unix milliseconds since when the connections of each rule are counted.
    pub async fn hits_since() -> Result<f64, String> {
        in_dir(|dir| Ok(records::with(dir, |r| r.hits.since as f64 * 1000.0))).await
    }

    /// Counts anew.
    pub async fn clear_hits() -> Result<(), String> {
        in_dir(|dir| {
            records::with(dir, |r| r.hits = core_lib::hits::Hits::start());
            records::save(dir);
            Ok(())
        })
        .await
    }

    /// Those that never match, as others before them take all they would.
    pub async fn covered() -> Result<Vec<Covered>, String> {
        let list = |dir: &std::path::Path| {
            Ok(core_lib::covered::list(&kernel::load_template(dir)?, dir, &kernel::binary(dir)))
        };
        let covered = in_dir(list).await?;
        Ok(covered.into_iter().map(|c| Covered { key: c.key, by: c.by }).collect())
    }

    /// What a rule can send traffic to.
    pub async fn targets() -> Result<Vec<String>, String> {
        in_dir(|dir| Ok(core_lib::rules::targets(&kernel::load_template(dir)?))).await
    }

    /// The groups, in the order of their rules.
    pub async fn groups() -> Result<Vec<RuleGroup>, String> {
        let groups = in_dir(|dir| Ok(core_lib::rule_groups::list(&kernel::load_template(dir)?))).await?;
        Ok(groups.into_iter().map(|g| RuleGroup { name: g.name, detail: g.detail, on: g.on }).collect())
    }

    /// Adds one before the others of `group`, or before all without one.
    pub async fn add(condition: Condition, target: String, note: String, group: String) -> Result<(), String> {
        let c = condition;
        in_dir(move |dir| rules::change(dir, |t| core_lib::rules::add(t, &c.kind, &c.value, &target, &note, &group)))
            .await
    }

    /// Adds one before all others that ends after so many minutes.
    pub async fn add_for(condition: Condition, target: String, note: String, minutes: u32) -> Result<(), String> {
        let c = condition;
        in_dir(move |dir| {
            let end = rules::end_after(minutes.into())?;
            rules::change(dir, |t| core_lib::rules::add_until(t, &c.kind, &c.value, &target, &note, end))
        })
        .await
    }

    /// Adds one for each value of a kind. With the name of a `set` they become a new set, and one rule names
    /// that. With `minutes` they end after that time, and are in no group.
    pub async fn add_many(
        kind: String,
        values: Vec<String>,
        set: String,
        target: String,
        note: String,
        group: String,
        minutes: Option<u32>,
    ) -> Result<(), String> {
        in_dir(move |dir| {
            let end = minutes.map(|m| rules::end_after(m.into())).transpose()?;
            let set = set.trim();
            rules::change(dir, |t| {
                if set.is_empty() {
                    return core_lib::rules::add_many(t, (&kind, &values), &target, &note, &group, end);
                }
                core_lib::rule_sets::add_own(t, set, &core_lib::rule_sets::lines(&kind, &values)?)?;
                core_lib::rules::add_many(t, ("rule_set", &[set.to_owned()]), &target, &note, &group, end)
            })
        })
        .await
    }

    /// Adds one for each of these sets, which are downloaded when they are not there yet. With `minutes`
    /// they end after that time, and are in no group.
    pub async fn add_for_sets(
        sets: Vec<SetSource>,
        target: String,
        note: String,
        group: String,
        minutes: Option<u32>,
    ) -> Result<(), String> {
        in_dir(move |dir| {
            let end = minutes.map(|m| rules::end_after(m.into())).transpose()?;
            let sets: Vec<_> = sets.into_iter().map(|s| (s.name, s.url)).collect();
            rule_sets::add_with_rules(dir, &sets, |t, name| match end {
                Some(end) => core_lib::rules::add_until(t, "rule_set", name, &target, &note, end),
                None => core_lib::rules::add(t, "rule_set", name, &target, &note, &group),
            })
        })
        .await
    }

    /// Lets one count, or not for now.
    pub async fn set_on(key: String, on: bool) -> Result<(), String> {
        in_dir(move |dir| rules::change(dir, |t| core_lib::rules::set_on(t, &key, on))).await
    }

    /// Makes one stay that would end.
    pub async fn keep(key: String) -> Result<(), String> {
        in_dir(move |dir| rules::change(dir, |t| core_lib::rules::keep(t, &key))).await
    }

    /// Sends what a rule matches somewhere else.
    pub async fn set_target(key: String, target: String) -> Result<(), String> {
        in_dir(move |dir| rules::change(dir, |t| core_lib::rules::set_target(t, &key, &target))).await
    }

    /// Changes the note of one, and with `condition` what a plain one matches. Gives the key it has then.
    pub async fn edit(key: String, condition: Option<Condition>, note: String) -> Result<String, String> {
        in_dir(move |dir| {
            let matching = condition.as_ref().map(|c| (c.kind.as_str(), c.value.as_str()));
            change(dir, |t| core_lib::rules::edit(t, &key, matching, &note))
        })
        .await
    }

    /// Puts one at the end of a group, or starts a group of that name with it. Gives the key it has then.
    pub async fn assign(key: String, group: String) -> Result<String, String> {
        in_dir(move |dir| change(dir, |t| core_lib::rule_groups::assign(t, &key, &group))).await
    }

    /// Changes a group's name and what is said about it.
    pub async fn edit_group(name: String, new_name: String, detail: String) -> Result<(), String> {
        in_dir(move |dir| rules::change(dir, |t| core_lib::rule_groups::edit(t, &name, &new_name, &detail))).await
    }

    /// Lets the rules of a group count, or not for now.
    pub async fn set_group_on(name: String, on: bool) -> Result<(), String> {
        in_dir(move |dir| rules::change(dir, |t| core_lib::rule_groups::set_on(t, &name, on))).await
    }

    /// Removes a group with its rules.
    pub async fn remove_group(name: String) -> Result<(), String> {
        in_dir(move |dir| rules::change(dir, |t| core_lib::rule_groups::remove(t, &name))).await
    }

    /// Moves the rules that stand in a row in the group of this one to a place among all such rows,
    /// counted from the first. Rules in a row without a group count as one.
    pub async fn move_group(key: String, to: u32) -> Result<(), String> {
        in_dir(move |dir| rules::change(dir, |t| core_lib::rule_groups::move_to(t, &key, to as usize))).await
    }

    /// Moves one before another, or behind all others without `before`.
    pub async fn move_before(key: String, before: Option<String>) -> Result<(), String> {
        in_dir(move |dir| rules::change(dir, |t| core_lib::rules::move_before(t, &key, before.as_deref()))).await
    }

    /// Removes one, and gives what puts it back.
    pub async fn remove(key: String) -> Result<String, String> {
        in_dir(move |dir| change(dir, |t| core_lib::rules::remove(t, &key))).await
    }

    /// Puts back one that was removed, by what that gave.
    pub async fn put_back(removed: String) -> Result<(), String> {
        in_dir(move |dir| rules::change(dir, |t| core_lib::rules::put_back(t, &removed))).await
    }

    /// Asks the running kernel where a domain or an address goes.
    pub async fn lookup(text: String) -> Result<Way, String> {
        let (condition, path) = in_dir(move |dir| kernel::lookup(dir, &text)).await?;
        Ok(Way { condition, path })
    }
}

/// A list of domains or addresses that rules name.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct RuleSet {
    /// The name rules use.
    pub name: String,
    /// Where it is downloaded from; `null` for one that is not.
    pub url: Option<String>,
    /// What is in one the user writes, with a condition to a line; `null` for the others.
    pub text: Option<String>,
    /// Unix milliseconds of the last success.
    pub updated: Option<f64>,
    /// Why the last download failed; the one before is then still in use.
    pub error: Option<String>,
    /// Failed downloads since the last success.
    pub failures: u32,
}

/// The rule sets. They are downloaded through the running kernel, which uses them at once.
#[module]
pub struct RuleSets;

#[module]
impl RuleSets {
    /// All of them, in the order of the config.
    pub async fn list() -> Result<Vec<RuleSet>, String> {
        let set = |s: core_lib::rule_sets::RuleSet| RuleSet {
            name: s.name,
            url: s.url,
            text: s.text,
            updated: s.state.updated.map(|t| t as f64 * 1000.0),
            error: s.state.error,
            failures: s.state.failures,
        };
        Ok(in_dir(rule_sets::list).await?.into_iter().map(set).collect())
    }

    /// Downloads one now, or all without a name. Failures are in their `error`.
    pub async fn update(name: Option<String>) -> Result<(), String> {
        in_dir(move |dir| rule_sets::update(dir, |s| s.url.is_some() && name.as_ref().is_none_or(|n| s.name == *n)))
            .await
            .map(drop)
    }

    /// Downloads and adds one. Without a `url` it is one of the common sets, by its name there.
    pub async fn add(name: String, url: String) -> Result<(), String> {
        in_dir(move |dir| rule_sets::add(dir, &name, &url)).await
    }

    /// Has one that is downloaded come from another address, which is tried first.
    pub async fn set_url(name: String, url: String) -> Result<(), String> {
        in_dir(move |dir| rule_sets::set_url(dir, &name, &url)).await
    }

    /// Adds one the user writes, with a condition to a line.
    pub async fn add_own(name: String, text: String) -> Result<(), String> {
        in_dir(move |dir| rules::change(dir, |t| core_lib::rule_sets::add_own(t, &name, &text))).await
    }

    /// Changes what is in one the user writes.
    pub async fn edit(name: String, text: String) -> Result<(), String> {
        in_dir(move |dir| rules::change(dir, |t| core_lib::rule_sets::edit(t, &name, &text))).await
    }

    /// Removes one that no rule names.
    pub async fn remove(name: String) -> Result<(), String> {
        in_dir(move |dir| rules::change(dir, |t| core_lib::rule_sets::remove(t, &name))).await
    }

    /// Downloads those whose time has come; whether there were any.
    pub async fn update_due() -> Result<bool, String> {
        in_dir(|dir| {
            let minutes = settings::load(dir)?.rule_set_minutes;
            rule_sets::update_due(dir, minutes)
        })
        .await
    }
}
