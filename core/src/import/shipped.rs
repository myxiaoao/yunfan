//! Brings back the rules that come with the app, into a template the user has changed since. What is the user's
//! own stays, and goes first as before.

use super::merge::{NewGroup, NewRule, Report, name_sets};
use crate::groups::Choice;
use crate::rule_groups::{self, RuleGroup};
use crate::rules::{self, GROUP, REJECT, UNTIL, bare, is_off, rules_mut, target};
use crate::subscription::unused;
use crate::tr;
use anyhow::{Context, Result};
use serde_json::{Value, json};
use std::collections::HashMap;

/// Another name than it has in the shipped template, for what is there already.
type Names = HashMap<String, String>;

/// `shipped` is a whole template. Of the rules with the same condition, that of the user makes room.
pub fn bring_back(shipped: &Value, template: &mut Value) -> Result<Report> {
    let mut report = Report { name: tr!("自带规则", "Rules Yunfan comes with"), ..Report::default() };
    let sets = add_sets(shipped, template, &mut report)?;
    let ways = add_groups(shipped, template, &mut report)?;
    let mut new: Vec<Value> = rules::rules(shipped).iter().filter(|r| r[GROUP].is_string()).cloned().collect();
    for rule in &mut new {
        name_sets(rule, &sets);
        if let Some(way) = rule["outbound"].as_str().and_then(|way| ways.get(way)) {
            rule["outbound"] = json!(way);
        }
    }
    let conditions: Vec<Value> = new.iter().map(bare).collect();
    let (own_groups, mut groups) = (rule_groups::list(template), rule_groups::list(shipped));
    // A rule works when neither it nor its group is off.
    let works = |rule: &Value, of: &[RuleGroup]| !is_off(rule) && of.iter().all(|g| g.on || rule[GROUP] != g.name);
    let all = rules_mut(template)?;
    let is_shipped = |r: &mut Value| target(r).is_some() && place_in(&conditions, r).is_some();
    let places: Vec<Option<usize>> =
        all.iter().filter(|r| target(r).is_some()).map(|r| place_in(&conditions, r)).collect();
    // Those of the user come first, and the others after them as they were shipped.
    report.reorders = !places.is_sorted();
    let old: Vec<Value> = all.extract_if(.., is_shipped).collect();
    for (rule, condition) in new.iter().zip(&conditions) {
        let to = target(rule).unwrap_or_default();
        let what = rules::describe(rule);
        let before = old.iter().find(|r| bare(r) == *condition);
        let what = match before.map(|b| (target(b).unwrap_or_default(), works(b, &own_groups))) {
            None if works(rule, &groups) => what,
            None => tr!("{what}（默认停用）", "{what} (disabled at first)"),
            Some((way, _)) if way != to && way == REJECT => tr!("{what}（原来拦截）", "{what} (blocked until now)"),
            Some((way, _)) if way != to => tr!("{what}（原来走 {way}）", "{what} (went to {way} until now)"),
            Some((_, worked)) if worked == works(rule, &groups) => {
                report.known += 1;
                continue;
            }
            Some((_, true)) => tr!("{what}（会停用）", "{what} (will be disabled)"),
            Some((_, false)) => tr!("{what}（原来停用）", "{what} (disabled until now)"),
        };
        report.rule_list.push(NewRule { what, target: to });
    }
    report.rules = report.rule_list.len();
    let end = all.iter().rposition(|r| target(r).is_some());
    // Without any there are only steps of the kernel, which come first.
    let end = end.map_or(all.len(), |last| last + 1);
    for group in &mut groups {
        let is_there = |name: &str| all.iter().any(|r| r[GROUP] == name);
        let Some(own) = own_groups.iter().find(|g| g.name == group.name && is_there(&g.name)) else { continue };
        if own.on == group.on {
            // What the user says of it is better known to them.
            group.detail = Some(&own.detail).filter(|d| !d.is_empty()).unwrap_or(&group.detail).clone();
            continue;
        }
        // The user's rules in it would start or stop to count.
        let name = unused(&group.name, |name| !is_there(name));
        new.iter_mut().filter(|r| r[GROUP] == group.name).for_each(|r| r[GROUP] = json!(name));
        group.name = name;
    }
    all.splice(end..end, new);
    for group in groups {
        rule_groups::edit(template, &group.name, &group.name, &group.detail)?;
        rule_groups::set_on(template, &group.name, group.on)?;
    }
    Ok(report)
}

/// Which of the shipped rules this one is.
fn place_in(conditions: &[Value], rule: &Value) -> Option<usize> {
    let condition = bare(rule);
    conditions.iter().position(|c| *c == condition).filter(|_| rule.get(UNTIL).is_none())
}

fn array<'a>(value: &'a mut Value, key: &str) -> Result<&'a mut Vec<Value>> {
    let object = value.as_object_mut().context(tr!("模板格式错误", "The template is damaged"))?;
    let all = object.entry(key).or_insert_with(|| json!([])).as_array_mut();
    all.context(tr!("模板格式错误", "The template is damaged"))
}

fn add_sets(shipped: &Value, template: &mut Value, report: &mut Report) -> Result<Names> {
    let all = array(&mut template["route"], "rule_set")?;
    let mut names = Names::new();
    for set in shipped["route"]["rule_set"].as_array().into_iter().flatten() {
        let tag = set["tag"].as_str().unwrap_or_default();
        let is_same = |s: &&Value| match set.get("url") {
            Some(url) => s.get("url") == Some(url),
            None => s["rules"] == set["rules"],
        };
        let name = match all.iter().find(is_same).and_then(|s| s["tag"].as_str()) {
            Some(there) => there.to_owned(),
            None => {
                // One of this name with something else in it is the user's.
                let name = unused(tag, |name| all.iter().all(|s| s["tag"] != name));
                let mut set = set.clone();
                set["tag"] = json!(name);
                all.push(set);
                report.sets.push(name.clone());
                name
            }
        };
        names.insert(tag.to_owned(), name);
    }
    Ok(names)
}

fn add_groups(shipped: &Value, template: &mut Value, report: &mut Report) -> Result<Names> {
    let last = template["route"]["final"].clone();
    let main = shipped["route"]["final"].as_str().unwrap_or_default();
    let all = array(template, "outbounds")?;
    let name_of = |group: &Value| group["tag"].as_str().unwrap_or_default().to_owned();
    let is_group = |o: &&Value| o["outbounds"].is_array() || o["nodes"].is_object();
    let there = |group: &Value| {
        if group["type"] == "direct" {
            return all.iter().find(|o| o["type"] == "direct").map(name_of);
        }
        let tag = name_of(group);
        let named = all.iter().filter(is_group).find(|o| name_of(o).eq_ignore_ascii_case(&tag));
        // Who gave the main way another name still has one.
        let main = || all.iter().filter(is_group).find(|o| tag == main && o["tag"] == last);
        named.or_else(main).map(name_of)
    };
    let (mut names, mut missing) = (Names::new(), vec![]);
    for group in shipped["outbounds"].as_array().into_iter().flatten() {
        match there(group) {
            Some(name) => drop(names.insert(name_of(group), name)),
            None => missing.push(group.clone()),
        }
    }
    // The fastest node is a choice of the main way. The user's own has what the user wants there.
    if names.contains_key(main) {
        missing.retain(|g| g["type"] != "urltest");
    }
    names.extend(missing.iter().map(|g| (name_of(g), name_of(g))));
    for mut group in missing {
        let members = group["outbounds"].as_array().into_iter().flatten().filter_map(Value::as_str);
        let members: Vec<String> = members.filter_map(|m| names.get(m).cloned()).collect();
        group["outbounds"] = json!(members);
        let choice = if group["type"] == "urltest" { Choice::Delay } else { Choice::User };
        report.groups.push(NewGroup { name: name_of(&group), choice, members });
        all.push(group);
    }
    Ok(names)
}
