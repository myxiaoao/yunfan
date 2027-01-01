//! The groups the rules are shown in. A group is the rules in a row that name it, so the order the
//! kernel goes by stays the one on the screen.

use crate::rules::{self, FROM, GROUP, find, key, rules, rules_mut, target, write};
use crate::tr;
use anyhow::{Context, Result, bail};
use serde_json::{Map, Value, json};

/// The template's key with what the user says about each group.
const DETAILS: &str = "rule_groups";
/// The template's key with the names of the groups whose rules do not count for now.
const PAUSED: &str = "paused_groups";

#[derive(Debug, Clone, PartialEq)]
pub struct RuleGroup {
    pub name: String,
    pub detail: String,
    /// Whether its rules count.
    pub on: bool,
}

/// In the order of their rules.
pub fn list(template: &Value) -> Vec<RuleGroup> {
    let detail = |name: &str| template[DETAILS][name].as_str().unwrap_or_default().to_owned();
    let mut groups: Vec<RuleGroup> = vec![];
    for run in runs(rules(template)) {
        if !run.name.is_empty() && groups.iter().all(|g| g.name != run.name) {
            groups.push(RuleGroup { detail: detail(&run.name), on: !is_paused(template, &run.name), name: run.name });
        }
    }
    groups
}

pub(crate) fn is_paused(template: &Value, name: &str) -> bool {
    template[PAUSED].as_array().is_some_and(|names| names.iter().any(|n| n == name))
}

/// Lets the rules of a group count, or not for now. They stay where they are.
pub fn set_on(template: &mut Value, name: &str, on: bool) -> Result<()> {
    if !on && list(template).iter().all(|g| g.name != name) {
        bail!(tr!("没有这个分组", "No such group"));
    }
    let mut paused = template[PAUSED].as_array().cloned().unwrap_or_default();
    paused.retain(|n| n != name);
    if !on {
        paused.push(json!(name));
    }
    let template = template.as_object_mut().context(tr!("模板格式错误", "The template is damaged"))?;
    match paused.is_empty() {
        true => drop(template.shift_remove(PAUSED)),
        false => drop(template.insert(PAUSED.into(), Value::Array(paused))),
    }
    Ok(())
}

/// Takes out the rules that do not count, for what the kernel gets.
pub fn leave_out_paused(template: &mut Value) -> Result<()> {
    let names = template[PAUSED].as_array().cloned().unwrap_or_default();
    // A template without rules may have no place for them.
    if !rules(template).is_empty() {
        rules_mut(template)?.retain(|r| !rules::is_off(r) && !names.contains(&r[GROUP]));
    }
    Ok(())
}

/// Puts a rule at the end of a group, or starts one with it where it is. Gives the key it has then.
pub fn assign(template: &mut Value, rule: &str, group: &str) -> Result<String> {
    let group = group.trim();
    if group.is_empty() {
        bail!(tr!("请填写分组名称", "Enter a name for the group"));
    }
    let index = find(template, rule)?;
    let all = rules_mut(template)?;
    let runs = runs(all);
    let own = runs
        .iter()
        .find(|r| r.at.contains(&index))
        .context(tr!("这条规则不能分组", "This rule cannot be in a group"))?;
    if own.name == group {
        return Ok(rule.to_owned());
    }
    // A new group takes the place before the one it leaves, which would otherwise come apart.
    let (to, is_new) = match runs.iter().rfind(|r| r.name == group) {
        Some(run) => (run.at[run.at.len() - 1] + 1, false),
        None => (own.at[0], true),
    };
    let mut rule = all.remove(index);
    write(&mut rule, GROUP, group);
    // Put elsewhere by hand it is the user's own, which the next import leaves alone.
    write(&mut rule, FROM, "");
    let to = if index < to { to - 1 } else { to };
    let moved = key(to, &rule);
    all.insert(to, rule);
    if is_new {
        // An earlier group of this name may have been paused.
        set_on(template, group, true)?;
        tidy(template);
    }
    Ok(moved)
}

/// Changes a group's name and what is said about it.
pub fn edit(template: &mut Value, name: &str, new_name: &str, detail: &str) -> Result<()> {
    let new_name = new_name.trim();
    if new_name.is_empty() {
        bail!(tr!("请填写分组名称", "Enter a name for the group"));
    }
    if new_name != name && list(template).iter().any(|g| g.name == new_name) {
        bail!(tr!("已有同名分组：{new_name}", "There already is a group of this name: {new_name}"));
    }
    if new_name != name {
        // An earlier group of this name may have been paused.
        set_on(template, new_name, true)?;
    }
    for rule in rules_mut(template)?.iter_mut().filter(|r| r[GROUP] == name) {
        write(rule, GROUP, new_name);
    }
    let details = template
        .as_object_mut()
        .context(tr!("模板格式错误", "The template is damaged"))?
        .entry(DETAILS)
        .or_insert_with(|| json!({}));
    if let Some(details) = details.as_object_mut() {
        details.shift_remove(name);
        details.insert(new_name.into(), json!(detail.trim()));
    }
    if is_paused(template, name) {
        set_on(template, name, true)?;
        set_on(template, new_name, false)?;
    }
    tidy(template);
    Ok(())
}

/// Moves the rules in a row that are in one group with the rule `key` to this place among all such rows,
/// counted from the first, or behind them all. A name would not do: others can stand between the rules of
/// one group.
pub fn move_to(template: &mut Value, key: &str, to: usize) -> Result<()> {
    let index = find(template, key)?;
    let all = rules_mut(template)?;
    let mut runs = runs(all);
    let at = runs.iter().position(|r| r.at.contains(&index)).context(tr!("没有这个分组", "No such group"))?;
    // The places stay, and with them the kernel's own steps between: only who has them changes.
    let places: Vec<usize> = runs.iter().flat_map(|r| r.at.iter().copied()).collect();
    let own = runs.remove(at);
    runs.insert(to.min(runs.len()), own);
    let moved: Vec<Value> = runs.iter().flat_map(|r| &r.at).map(|i| all[*i].clone()).collect();
    for (place, rule) in places.into_iter().zip(moved) {
        all[place] = rule;
    }
    Ok(())
}

/// Removes a group with its rules.
pub fn remove(template: &mut Value, name: &str) -> Result<()> {
    if list(template).iter().all(|g| g.name != name) {
        bail!(tr!("没有这个分组", "No such group"));
    }
    rules_mut(template)?.retain(|r| r[GROUP] != name);
    set_on(template, name, true)?;
    tidy(template);
    Ok(())
}

/// Takes out what is only for the user: the kernel refuses keys it does not know.
pub fn strip(config: &mut Value) {
    if let Some(config) = config.as_object_mut() {
        config.shift_remove(DETAILS);
        config.shift_remove(PAUSED);
    }
    for rule in config["route"]["rules"].as_array_mut().into_iter().flatten() {
        rules::strip(rule);
    }
}

/// Rules in a row with the same group.
struct Run {
    name: String,
    /// Where they are among all rules.
    at: Vec<usize>,
}

fn runs(rules: &[Value]) -> Vec<Run> {
    let mut runs: Vec<Run> = vec![];
    for (i, rule) in rules.iter().enumerate().filter(|(_, r)| target(r).is_some()) {
        let name = rule[GROUP].as_str().unwrap_or_default();
        match runs.last_mut() {
            Some(run) if run.name == name => run.at.push(i),
            _ => runs.push(Run { name: name.into(), at: vec![i] }),
        }
    }
    runs
}

/// Forgets what was said about groups that have no rules any more.
fn tidy(template: &mut Value) {
    let names: Vec<String> = list(template).into_iter().map(|g| g.name).collect();
    let details: Map<String, Value> = template[DETAILS].as_object().cloned().unwrap_or_default();
    let used: Map<String, Value> =
        details.into_iter().filter(|(name, text)| names.contains(name) && *text != "").collect();
    if let Some(template) = template.as_object_mut() {
        template.shift_remove(DETAILS);
        if !used.is_empty() {
            template.insert(DETAILS.into(), Value::Object(used));
        }
    }
}
