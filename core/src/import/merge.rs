//! Adds what a file has to the user's own template and subscriptions.

use super::{Draft, Group, Rule, Skipped, rest_stays};
use crate::config::tag_prefix;
use crate::groups::{self, Choice, Nodes};
use crate::rule_groups;
use crate::rule_sets;
use crate::rules::{self, FROM, GROUP, REJECT, UNTIL, bare, rules_mut, target, write};
use crate::subscription::{Store, plain, unused};
use crate::tr;
use anyhow::{Context, Result};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

/// More rules than this come as fewer, each with many values: nobody goes through them one by one.
const MANY: usize = 300;
/// The group that takes what no rule sends elsewhere by name.
const MAIN: &str = "PROXY";
/// What a pattern for nodes by their names begins with.
const BY_NAME: &str = "^(?:";

/// A policy group that comes in, for the user to look at.
#[derive(Debug, Clone, PartialEq)]
pub struct NewGroup {
    pub name: String,
    pub choice: Choice,
    /// What it holds, in the words of the file.
    pub members: Vec<String>,
}

/// A rule that comes in, for the user to look at.
#[derive(Debug, Clone, PartialEq)]
pub struct NewRule {
    pub what: String,
    pub target: String,
}

/// What came of it.
#[derive(Debug, Default)]
pub struct Report {
    /// The name of its nodes.
    pub name: String,
    /// The name of its group of rules.
    pub rule_group: String,
    /// The nodes it adds.
    pub nodes: usize,
    /// Whether a subscription keeps its nodes up to date.
    pub follows: bool,
    /// Where the file sends what no rule takes, when that is another way than now.
    pub rest: Option<String>,
    /// The names of new subscriptions.
    pub subscriptions: Vec<String>,
    pub groups: Vec<NewGroup>,
    /// The names of new sets, which are still to be downloaded.
    pub sets: Vec<String>,
    pub rules: usize,
    /// Those rules one by one, though many may come as one.
    pub rule_list: Vec<NewRule>,
    /// Rules that were there already.
    pub known: usize,
    /// Whether rules of an earlier import made room.
    pub replaces: bool,
    /// Whether rules that were there are matched in another order.
    pub reorders: bool,
    /// Whether a group looks for its nodes by the names they have now.
    pub picks_by_name: bool,
    pub skipped: Vec<Skipped>,
}

/// What the user wants of it, besides what is there to add.
#[derive(Debug, Default)]
pub struct Wish<'a> {
    /// What tells it from others: its address, its place, or the name it gives itself. What came from
    /// there before makes room, and nothing else does.
    pub from: &'a str,
    /// Whether that is an address a subscription can follow.
    pub follows: bool,
    /// Whether what no rule takes goes where the file sends it.
    pub takes_rest: bool,
}

/// `name` is for a file that has none of its own.
pub fn merge(mut draft: Draft, name: &str, wish: &Wish, template: &mut Value, store: &mut Store) -> Result<Report> {
    let name = plain(draft.name.as_deref().filter(|n| !n.is_empty()).unwrap_or(name));
    let mut report = Report { skipped: std::mem::take(&mut draft.skipped), ..Report::default() };
    let source = rules::source(wish.from);
    let refused = draft.nodes.iter().filter(|n| n.outbound.is_err()).map(|n| n.name.clone()).collect();
    let owner = add_nodes(&mut draft, &name, wish, &source, store, &mut report)?;
    let name = owner.clone().unwrap_or(name);
    let before = rules::rules(template).iter().find(|r| r[FROM] == source.as_str());
    let before = before.and_then(|r| r[GROUP].as_str().map(str::to_owned));
    let is_free = |name: &str| rule_groups::list(template).iter().all(|g| g.name != name);
    let rule_group = before.unwrap_or_else(|| unused(&name, is_free));
    let providers = add_subscriptions(&draft, store, &mut report)?;
    let others = store.subscriptions.iter().map(|s| s.name.clone()).filter(|name| owner.as_ref() != Some(name));
    let others = others.collect();
    let names =
        Names { nodes: draft.nodes.iter().map(|n| n.name.clone()).collect(), refused, owner, others, providers };
    add_groups(&mut draft, &names, template, &mut report)?;
    let sets = add_sets(&draft, template, &mut report)?;
    add_rules(&draft, &rule_group, &source, &sets, template, &mut report)?;
    report.rest = rest(&draft, template);
    if let Some(rest) = report.rest.as_ref().filter(|_| wish.takes_rest) {
        template["route"]["final"] = json!(rest);
        report.skipped.retain(|s| s.why != rest_stays());
    }
    (report.name, report.rule_group) = (name, rule_group);
    Ok(report)
}

fn rest(draft: &Draft, template: &Value) -> Option<String> {
    let policy = draft.rest.as_ref().filter(|_| !draft.is_module)?;
    outbound(policy, draft, template).filter(|to| to != REJECT && template["route"]["final"] != to.as_str())
}

/// What the file's names became.
struct Names {
    nodes: HashSet<String>,
    /// The nodes that cannot be used.
    refused: HashSet<String>,
    /// The subscription that holds the file's own nodes.
    owner: Option<String>,
    /// The other subscriptions there are.
    others: HashSet<String>,
    providers: HashMap<String, String>,
}

/// ` / ` stands between a subscription and its node, so no name has it.
fn add_nodes(
    draft: &mut Draft,
    name: &str,
    wish: &Wish,
    source: &str,
    store: &mut Store,
    report: &mut Report,
) -> Result<Option<String>> {
    for node in &draft.nodes {
        if let Err(why) = &node.outbound {
            report.skipped.push(Skipped { what: tr!("节点 {}", "Node {}", node.name), why: why.clone() });
        }
    }
    draft.nodes.retain(|n| n.outbound.is_ok());
    if draft.nodes.is_empty() {
        return Ok(None);
    }
    report.follows = wish.follows;
    // A subscription that is there already has them.
    let is_known = wish.follows && store.at(wish.from).is_some();
    report.nodes = if is_known { 0 } else { draft.nodes.len() };
    match wish.follows {
        true => store.follow(name, wish.from, draft.nodes.clone()).map(|s| s.name.clone()),
        false => store.put_manual(name, source, draft.nodes.clone()),
    }
    .map(Some)
}

/// Gives the name here for each name there.
fn add_subscriptions(draft: &Draft, store: &mut Store, report: &mut Report) -> Result<HashMap<String, String>> {
    let mut names = HashMap::new();
    for (name, url) in &draft.providers {
        let known = store.subscriptions.iter().find(|s| s.url == *url).map(|s| s.name.clone());
        let own = match known {
            Some(known) => known,
            None => {
                let free = store.unused_name(name);
                store.add(&free, url)?;
                report.subscriptions.push(free.clone());
                free
            }
        };
        names.insert(name.clone(), own);
    }
    Ok(names)
}

fn add_groups(draft: &mut Draft, names: &Names, template: &mut Value, report: &mut Report) -> Result<()> {
    let mut left = std::mem::take(&mut draft.groups);
    // What is only a name for refusing is no group here.
    left.retain(|g| {
        let refuses = g.members.first().is_some_and(|m| is_reject(m));
        if refuses {
            draft.aliases.insert(g.name.clone(), REJECT.into());
        }
        !refuses
    });
    // A group can only hold those that are there, so the ones that others hold come first.
    loop {
        let waiting: HashSet<String> = left.iter().map(|g| plain(&g.name)).collect();
        let (ready, rest): (Vec<Group>, Vec<Group>) =
            left.into_iter().partition(|g| !g.members.iter().any(|m| waiting.contains(&plain(m))));
        left = rest;
        if ready.is_empty() {
            break;
        }
        for group in ready {
            let name = plain(&group.name);
            let mut new = group_of(&group, &name, draft, names, template);
            // It held nodes, and what is left of it would only go directly.
            let direct = direct_index(template).and_then(|i| groups::choices(template).get(i).cloned());
            if new.nodes.is_none()
                && group.members.iter().any(|m| names.refused.contains(m))
                && new.members.iter().all(|m| Some(m) == direct.as_ref())
            {
                let why = tr!("其中的节点都不能使用", "none of its nodes can be used");
                report.skipped.push(Skipped { what: tr!("策略组 {name}", "Policy group {name}"), why });
                continue;
            }
            let by_name = |g: &groups::Group| g.nodes.as_ref().is_some_and(|nodes| is_by_name(nodes, names));
            let known = groups::list(template).into_iter().find(|g| g.name == name);
            // One that came from here before looks for its nodes by the names they had then.
            let old = known.filter(|old| by_name(old) && new.nodes.is_some());
            if let Some(old) = &old {
                new = groups::Group { nodes: new.nodes, ..old.clone() };
            } else if groups::choices(template).contains(&name) {
                // One of the same name does its work: the user made it.
                if !groups::list(template).contains(&new) {
                    let why = tr!(
                        "已有同名的策略组，继续用现有的",
                        "there already is a policy group of this name, which stays"
                    );
                    report.skipped.push(Skipped { what: tr!("策略组 {name}", "Policy group {name}"), why });
                }
                continue;
            }
            report.picks_by_name |= by_name(&new);
            // One the user changed starts with what they made its first.
            let starts_as_there = old.is_none() || groups::has_start(template, &name);
            let saved = groups::save(template, old.as_ref().map(|g| g.name.as_str()), &new);
            // The file's first member is the one in use there until somebody chooses.
            let first = group.members.first().filter(|m| new.choice == Choice::User && names.nodes.contains(*m));
            if let (Ok(()), true, Some(first), Some(owner)) = (&saved, starts_as_there, first, &names.owner) {
                groups::start_with(template, &name, &format!("{}{first}", tag_prefix(owner)))?;
            }
            match saved {
                Ok(()) if old.is_some() => {}
                Ok(()) => {
                    let members = words(&group, names);
                    report.groups.push(NewGroup { name, choice: new.choice, members });
                }
                Err(e) => report
                    .skipped
                    .push(Skipped { what: tr!("策略组 {name}", "Policy group {name}"), why: format!("{e:#}") }),
            }
        }
    }
    let circular = left.into_iter().map(|g| Skipped {
        what: tr!("策略组 {}", "Policy group {}", g.name),
        why: tr!("互相包含", "they contain each other"),
    });
    report.skipped.extend(circular);
    Ok(())
}

fn words(group: &Group, names: &Names) -> Vec<String> {
    let all = group.all.then(|| tr!("全部节点", "all nodes"));
    let filter = Some(&group.filter).filter(|f| !f.is_empty()).map(|f| tr!("名称匹配 {f}", "names like {f}"));
    let members = group.members.iter().filter(|m| !names.refused.contains(*m));
    members.chain(&group.providers).cloned().chain(all).chain(filter).collect()
}

fn group_of(group: &Group, name: &str, draft: &Draft, names: &Names, template: &Value) -> groups::Group {
    let known = groups::choices(template);
    let members = group.members.iter().filter_map(|m| outbound(m, draft, template)).filter(|m| known.contains(m));
    let own: Vec<&String> = group.members.iter().filter(|m| names.nodes.contains(*m)).collect();
    let mut subscriptions: Vec<String> =
        group.providers.iter().filter_map(|p| names.providers.get(p).cloned()).collect();
    if group.all {
        subscriptions.extend(names.providers.values().cloned());
    }
    let mut filter = group.filter.clone();
    if let Some(owner) = names.owner.as_ref().filter(|_| group.all || !own.is_empty()) {
        // The nodes by their names, unless that is all of them.
        if subscriptions.is_empty() && !group.all && own.len() < names.nodes.len() {
            let names: Vec<_> = own.iter().map(|n| fancy_regex::escape(n).into_owned()).collect();
            filter = format!("{BY_NAME}{})$", names.join("|"));
        } else if !group.all && filter.is_empty() && own.len() < names.nodes.len() {
            // A pattern is for all of its subscriptions, so it says which of the file's nodes are not in.
            let mut others: Vec<_> = names.nodes.iter().filter(|n| !own.contains(n)).collect();
            others.sort();
            let others: Vec<_> = others.iter().map(|n| fancy_regex::escape(n).into_owned()).collect();
            filter = format!("^(?!(?:{})$)", others.join("|"));
        }
        subscriptions.push(owner.clone());
    }
    subscriptions.sort();
    subscriptions.dedup();
    let nodes =
        (!subscriptions.is_empty()).then(|| Nodes { filter, subscriptions, countries: vec![], services: vec![] });
    let mut members: Vec<String> = members.collect();
    let mut seen = HashSet::new();
    members.retain(|m| seen.insert(m.clone()));
    // The kernel tests all members of such a group, and the direct way would always win.
    if group.choice != Choice::User {
        members.retain(|m| known.iter().position(|k| k == m) != direct_index(template));
    }
    groups::Group { name: name.to_owned(), choice: group.choice, members, nodes, locked: false }
}

/// Whether these are some of the file's own nodes, as [`group_of`] picks them. The subscription may have
/// had another name before it was removed, and the page for groups lets a pattern take either case.
fn is_by_name(nodes: &Nodes, names: &Names) -> bool {
    let is_own = !nodes.subscriptions.is_empty() && nodes.subscriptions.iter().all(|s| !names.others.contains(s));
    is_own && nodes.filter.trim_start_matches("(?i)").starts_with(BY_NAME)
}

fn direct_index(template: &Value) -> Option<usize> {
    template["outbounds"].as_array()?.iter().position(|o| o["type"] == "direct")
}

fn is_reject(policy: &str) -> bool {
    policy == "REJECT" || policy.starts_with("REJECT-")
}

/// What a name of the file leads to here: a group, the direct way or [`REJECT`].
fn outbound(policy: &str, draft: &Draft, template: &Value) -> Option<String> {
    let policy = draft.aliases.get(policy).map_or(policy, String::as_str);
    if is_reject(policy) {
        return Some(REJECT.into());
    }
    let known = groups::choices(template);
    if policy == "DIRECT" {
        return known.get(direct_index(template)?).cloned();
    }
    Some(plain(policy)).filter(|p| known.contains(p))
}

/// Gives the name here for the address of each set.
fn add_sets(draft: &Draft, template: &mut Value, report: &mut Report) -> Result<HashMap<String, String>> {
    let mut names = HashMap::new();
    for (url, name) in &draft.sets {
        let name = match rule_sets::name_of(template, url) {
            Some(known) => known,
            None => {
                let name = rule_sets::add_as(template, name, url)?;
                report.sets.push(name.clone());
                name
            }
        };
        names.insert(url.clone(), name);
    }
    Ok(names)
}

fn add_rules(
    draft: &Draft,
    name: &str,
    source: &str,
    sets: &HashMap<String, String>,
    template: &mut Value,
    report: &mut Report,
) -> Result<()> {
    // The user may have moved those that were there.
    let place = rules_mut(template)?.iter().position(|r| r[FROM] == source);
    let off: HashSet<String> = rules_mut(template)?
        .extract_if(.., |r| r[FROM] == source)
        .filter(rules::is_off)
        .flat_map(|r| each_alone(&bare(&r)))
        .collect();
    report.replaces = place.is_some();
    // What comes in anew counts, also where the one before was paused.
    rule_groups::set_on(template, name, true)?;
    let mut counting = template.clone();
    rule_groups::leave_out_paused(&mut counting)?;
    // One that ends does not stand for the one that is there after that.
    let lasting = rules::rules(&counting).iter().filter(|r| r.get(UNTIL).is_none());
    let mut known: HashSet<String> = lasting.map(|r| bare(r).to_string()).collect();
    let mut unknown: HashSet<&str> = HashSet::new();
    let mut new: Vec<New> = vec![];
    for Rule { condition, policy } in &draft.rules {
        let to = match outbound(policy, draft, template) {
            Some(to) => to,
            None => {
                let main = draft.is_module.then(|| main_way(template)).flatten();
                if unknown.insert(policy) {
                    let why = main.as_ref().map_or(
                        tr!("没有导入，相关规则已跳过", "not imported; its rules were skipped"),
                        |m| tr!("在云帆中没有，改走 {m}", "not in Yunfan; goes to {m} instead"),
                    );
                    report.skipped.push(Skipped { what: tr!("策略 {policy}", "Policy {policy}"), why });
                }
                let Some(main) = main else { continue };
                main
            }
        };
        let mut condition = condition.clone();
        name_sets(&mut condition, sets);
        if known.insert(condition.to_string()) {
            // One the user turned off by itself is not to come back on.
            let is_off = each_alone(&condition).iter().all(|c| off.contains(c));
            new.push(New { condition, to, is_off });
        } else {
            report.known += 1;
        }
    }
    report.rules = new.len();
    report.rule_list =
        new.iter().map(|r| NewRule { what: rules::describe(&r.condition), target: r.to.clone() }).collect();
    if new.len() > MANY {
        new = joined(new);
    }
    let rules = rules_mut(template)?;
    let end = rules.iter().rposition(|r| target(r).is_some()).map_or(rules.len(), |i| i + 1);
    let at = place.map_or(end, |place| place.min(end));
    let new = new.into_iter().map(|New { condition: mut rule, to, is_off }| {
        rules::put_on(&mut rule, !is_off);
        write(&mut rule, GROUP, name);
        write(&mut rule, FROM, source);
        rules::set(&mut rule, &to);
        rule
    });
    rules.splice(at..at, new);
    Ok(())
}

/// Where modules send what the user's own config decides.
fn main_way(template: &Value) -> Option<String> {
    let known = groups::choices(template);
    if known.iter().any(|k| k == MAIN) {
        Some(MAIN.into())
    } else {
        template["route"]["final"].as_str().map(str::to_owned)
    }
}

/// Puts the names of the sets in the place of what `names` knows them by.
pub(super) fn name_sets(condition: &mut Value, names: &HashMap<String, String>) {
    for part in condition.get_mut("rules").and_then(Value::as_array_mut).into_iter().flatten() {
        name_sets(part, names);
    }
    for set in condition.get_mut("rule_set").and_then(Value::as_array_mut).into_iter().flatten() {
        if let Some(name) = set.as_str().and_then(|set| names.get(set)) {
            *set = json!(name);
        }
    }
}

/// A rule that comes in, before it is one of the template.
struct New {
    condition: Value,
    to: String,
    is_off: bool,
}

/// The one thing a condition looks at, with its values.
fn single(condition: &Value) -> Option<(&String, &Vec<Value>)> {
    let (field, values) = condition.as_object().filter(|c| c.len() == 1)?.iter().next()?;
    Some((field, values.as_array()?))
}

/// The conditions that were made one by [`joined`], each as a text to know it by.
fn each_alone(condition: &Value) -> Vec<String> {
    match single(condition) {
        Some((field, values)) => values.iter().map(|v| json!({ field: [v] }).to_string()).collect(),
        None => vec![condition.to_string()],
    }
}

/// Makes one rule of those in a row that look at the same thing and lead to the same place.
fn joined(rules: Vec<New>) -> Vec<New> {
    let mut joined: Vec<New> = vec![];
    for rule in rules {
        if let Some(last) = joined.last_mut()
            && last.to == rule.to
            && last.is_off == rule.is_off
            && let Some((field, new)) = single(&rule.condition)
            && single(&last.condition).is_some_and(|(f, _)| f == field)
            && let Some(all) = last.condition[field].as_array_mut()
        {
            all.extend(new.iter().cloned());
            continue;
        }
        joined.push(rule);
    }
    joined
}

/// Takes sets that could not be downloaded out again, with the rules that name them. Gives how many
/// rules that were.
pub fn drop_sets(template: &mut Value, names: &[String]) -> Result<usize> {
    let rules = rules_mut(template)?;
    let before = rules.len();
    rules.retain(|r| !names.iter().any(|n| rule_sets::names_set(r, n)));
    let count = before - rules.len();
    let sets =
        template["route"]["rule_set"].as_array_mut().context(tr!("模板缺少规则集", "The template has no rule sets"))?;
    sets.retain(|s| !names.iter().any(|n| s["tag"] == n.as_str()));
    Ok(count)
}
