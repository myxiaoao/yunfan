//! The routing rules of the user's template.
//!
//! A rule may also have keys of the app's own, which the kernel never sees: `note`, a few words about
//! it, `group`, the name of the group it is shown in, `until`, the unix second at which it ends, `off`, that
//! it does not count for now, and `from`, what tells the config it was brought in from. `rule_groups` of the template says more about
//! the groups by their names.

use crate::tr;
use crate::{config, groups, lan, ports, rule_groups, rule_sets, tailscale};
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

pub const REJECT: &str = "REJECT";
/// The group that global mode uses, when the template has it.
const GLOBAL: &str = "GLOBAL";
/// The key of the last rule, which takes what no other matched.
const FINAL: &str = "final";
pub(crate) const NOTE: &str = "note";
pub(crate) const GROUP: &str = "group";
pub(crate) const UNTIL: &str = "until";
pub(crate) const OFF: &str = "off";
/// What [`crate::changes`] knows a rule by while it changes several.
pub(crate) const MARK: &str = "_id";
pub(crate) const FROM: &str = "from";
const APP: &str = ".app";
/// The values of one rule that are named; an import can bring thousands.
const SHOWN: usize = 30;
/// What the last rule is called.
pub fn others() -> String {
    tr!("其他流量", "Other traffic")
}

/// The group of the rules that end.
pub fn passing() -> String {
    tr!("临时规则", "Temporary rules")
}

/// What a rule can be made of. `port` also takes a range.
///
/// A program that ends in [`APP`] stands for all that is inside of that app.
const KINDS: [&str; 7] = ["domain_suffix", "domain", "domain_keyword", "process_name", "ip_cidr", "port", "rule_set"];

#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    /// Names the rule for a change, and only while the rules stay as they were listed.
    pub key: String,
    /// What it matches: the kind in a word, and the value.
    pub label: String,
    pub value: String,
    /// An outbound's tag, or [`REJECT`].
    pub target: String,
    pub note: String,
    /// The group it is in, or empty.
    pub group: String,
    /// The unix second at which it ends.
    pub until: Option<u64>,
    /// Whether it counts, as long as its group does.
    pub on: bool,
    /// What it matches as the config has it, which stays the same in another place.
    pub condition: String,
    /// What [`edit`] can change: the kind and the value of a rule as [`add`] makes them.
    pub simple: Option<(String, String)>,
}

/// The rules that send traffic somewhere, in order. The kernel's own steps between them are left out.
pub fn list(template: &Value) -> Vec<Rule> {
    let mut rules: Vec<Rule> = rules(template)
        .iter()
        .enumerate()
        .filter_map(|(i, rule)| {
            let (label, value) = parts(rule);
            let condition = condition_of(rule);
            let text = |key: &str| rule[key].as_str().unwrap_or_default().to_owned();
            let (note, group) = (text(NOTE), text(GROUP));
            Some(Rule {
                key: key(i, rule),
                label,
                value,
                target: target(rule)?,
                note,
                group,
                until: until(rule),
                on: !is_off(rule),
                condition,
                simple: simple(rule),
            })
        })
        .collect();
    if let Some(target) = template["route"]["final"].as_str() {
        rules.push(Rule {
            key: FINAL.into(),
            label: others(),
            value: String::new(),
            target: target.into(),
            note: String::new(),
            // It ends the last group: what that leaves is what it takes. It counts though that may not.
            group: rules
                .last()
                .map(|r| r.group.clone())
                .filter(|g| !rule_groups::is_paused(template, g))
                .unwrap_or_default(),
            until: None,
            on: true,
            condition: String::new(),
            simple: None,
        });
    }
    rules
}

/// The rule with this condition, when there is one.
pub fn with_condition(template: &Value, kind: &str, value: &str) -> Result<Option<Rule>> {
    let wanted = condition(template, kind, value)?.to_string();
    Ok(list(template).into_iter().find(|r| r.condition == wanted))
}

/// What a rule can send traffic to.
pub fn targets(template: &Value) -> Vec<String> {
    let outbounds = template["outbounds"].as_array().map(Vec::as_slice).unwrap_or_default();
    let mut targets: Vec<String> = outbounds.iter().filter_map(|o| o["tag"].as_str().map(str::to_owned)).collect();
    targets.push(REJECT.into());
    targets
}

/// A rule on its own, as [`add`] makes them.
pub fn make(template: &Value, kind: &str, value: &str, target: &str) -> Result<Value> {
    let mut rule = condition(template, kind, value)?;
    set(&mut rule, target);
    Ok(rule)
}

/// The kind, the value and the target of such a rule.
pub fn parts_of(rule: &Value) -> Option<(String, String, String)> {
    let (kind, value) = simple(rule)?;
    Some((kind, value, target(rule)?))
}

/// Adds a rule in place of any with the same condition, whose note it takes over when it has none:
/// before the others of its group, or before all without one.
pub fn add(template: &mut Value, kind: &str, value: &str, target: &str, note: &str, group: &str) -> Result<()> {
    let mut rule = condition(template, kind, value)?;
    let rules = rules_mut(template)?;
    let same: Vec<Value> = rules.extract_if(.., |r| has_condition(r, &rule)).collect();
    let old_note = same.iter().find_map(|r| r[NOTE].as_str()).unwrap_or_default();
    write(&mut rule, NOTE, if note.trim().is_empty() { old_note } else { note });
    write(&mut rule, GROUP, group);
    set(&mut rule, target);
    let in_group = rules.iter().position(|r| !group.is_empty() && r[GROUP] == group);
    rules.insert(in_group.unwrap_or_else(|| first(rules)), rule);
    // An earlier group of this name may have been paused.
    if in_group.is_none() { rule_groups::set_on(template, group, true) } else { Ok(()) }
}

/// Adds a rule that ends at the unix second `end`, before all others. The rule with the same condition
/// that does not end stays, and decides again after that.
pub fn add_until(template: &mut Value, kind: &str, value: &str, target: &str, note: &str, end: u64) -> Result<()> {
    let mut rule = condition(template, kind, value)?;
    let rules = rules_mut(template)?;
    rules.retain(|r| until(r).is_none() || !has_condition(r, &rule));
    write(&mut rule, NOTE, note);
    write(&mut rule, GROUP, &passing());
    rule[UNTIL] = json!(end);
    set(&mut rule, target);
    rules.insert(first(rules), rule);
    // It has only this while to count.
    rule_groups::set_on(template, &passing(), true)
}

/// Adds one for each value, in their order. With `end` they end then, and are in no group of the user's.
pub fn add_many(
    template: &mut Value,
    (kind, values): (&str, &[String]),
    target: &str,
    note: &str,
    group: &str,
    end: Option<u64>,
) -> Result<()> {
    // Each goes before the one added last.
    values.iter().rev().try_for_each(|value| match end {
        Some(end) => add_until(template, kind, value, target, note, end),
        None => add(template, kind, value, target, note, group),
    })
}

/// Makes a rule stay that would end.
pub fn keep(template: &mut Value, key: &str) -> Result<()> {
    let index = find(template, key)?;
    let rule = rules_mut(template)?.remove(index);
    let (kind, value, target) =
        parts_of(&rule).context(tr!("这条规则不能在这里修改", "This rule cannot be changed here"))?;
    add(template, &kind, &value, &target, rule[NOTE].as_str().unwrap_or_default(), "")
}

/// Takes out the rules that have ended by `now`, and gives them in words.
pub fn expire(template: &mut Value, now: u64) -> Result<Vec<String>> {
    let has_ended = |r: &mut Value| until(r).is_some_and(|end| end <= now);
    Ok(rules_mut(template)?.extract_if(.., has_ended).map(|r| describe(&r)).collect())
}

/// When the next rule ends.
pub fn next_end(template: &Value) -> Option<u64> {
    rules(template).iter().filter_map(until).min()
}

fn until(rule: &Value) -> Option<u64> {
    rule[UNTIL].as_u64()
}

pub(crate) fn is_off(rule: &Value) -> bool {
    rule[OFF] == true
}

/// Lets a rule count, or not for now. It stays where it is.
pub fn set_on(template: &mut Value, key: &str, on: bool) -> Result<()> {
    let index = find(template, key)?;
    put_on(&mut rules_mut(template)?[index], on);
    Ok(())
}

pub(crate) fn put_on(rule: &mut Value, on: bool) {
    match rule.as_object_mut() {
        Some(rule) if on => drop(rule.shift_remove(OFF)),
        Some(rule) => drop(rule.insert(OFF.into(), json!(true))),
        None => {}
    }
}

/// Changes a rule's note, and with `matching`, its kind and value, what it matches. It stays in its
/// place with its target. Gives the key it has then.
pub fn edit(template: &mut Value, key: &str, matching: Option<(&str, &str)>, note: &str) -> Result<String> {
    let index = find(template, key)?;
    let matching = matching.map(|(kind, value)| condition(template, kind, value)).transpose()?;
    let rules = rules_mut(template)?;
    if let Some(mut rule) = matching {
        let old = &rules[index];
        let target = target(old)
            .filter(|_| simple(old).is_some())
            .context(tr!("这条规则不能在这里修改", "This rule cannot be changed here"))?;
        if rules.iter().enumerate().any(|(i, r)| i != index && until(r) == until(old) && has_condition(r, &rule)) {
            bail!(tr!("已有相同条件的规则", "There already is a rule with this condition"));
        }
        // With another condition it is the user's own, which the next import leaves alone.
        if has_condition(old, &rule) {
            write(&mut rule, FROM, old[FROM].as_str().unwrap_or_default());
        }
        write(&mut rule, GROUP, old[GROUP].as_str().unwrap_or_default());
        if let Some(end) = until(old) {
            rule[UNTIL] = json!(end);
        }
        put_on(&mut rule, !is_off(old));
        set(&mut rule, &target);
        rules[index] = rule;
    }
    write(&mut rules[index], NOTE, note);
    Ok(self::key(index, &rules[index]))
}

/// Moves a rule before another, or behind all others.
pub fn move_before(template: &mut Value, key: &str, before: Option<&str>) -> Result<()> {
    let from = find(template, key)?;
    let before = before.map(|b| find(template, b)).transpose()?;
    let rules = rules_mut(template)?;
    let last = rules.iter().rposition(|r| target(r).is_some()).map_or(rules.len(), |i| i + 1);
    let to = before.unwrap_or(last);
    let rule = rules.remove(from);
    rules.insert(if from < to { to - 1 } else { to }, rule);
    Ok(())
}

fn condition(template: &Value, kind: &str, value: &str) -> Result<Value> {
    let value = value.trim();
    let value = if matches!(kind, "domain_suffix" | "domain") { domain(value) } else { value };
    let lower = value.to_lowercase();
    let value = if DOMAINS.contains(&kind) { &lower } else { value };
    if value.is_empty() {
        bail!(tr!("请填写规则内容", "Enter what to match"));
    }
    if !KINDS.contains(&kind) {
        bail!(tr!("不支持的规则类型：{kind}", "Unsupported kind of rule: {kind}"));
    }
    // The kernel's check lets this pass, and the kernel then ends over it.
    let mut sets = template["route"]["rule_set"].as_array().into_iter().flatten();
    if kind == "rule_set" && !sets.any(|s| s["tag"] == value) {
        bail!(tr!("没有规则集「{value}」", "No rule set “{value}”"));
    }
    match (kind, value.strip_suffix(APP)) {
        ("port", _) => ports(value),
        // Many apps leave the network to helpers with names of their own, which are inside the app too.
        ("process_name", Some(name)) => {
            Ok(json!({ "process_path_regex": [format!("/{}/", fancy_regex::escape(&format!("{name}{APP}")))] }))
        }
        _ => Ok(json!({ kind: [value] })),
    }
}

/// The app that a pattern as [`condition`] makes them is about.
fn app_of(pattern: &str) -> Option<String> {
    let name = pattern.strip_prefix('/')?.strip_suffix('/')?.replace('\\', "");
    let is_whole = name.ends_with(APP) && format!("/{}/", fancy_regex::escape(&name)) == pattern;
    is_whole.then_some(name)
}

/// `443`, or a range as `8000-9000`.
fn ports(text: &str) -> Result<Value> {
    let port = |text: &str| text.trim().parse::<u16>().ok().filter(|p| *p > 0);
    let ports = match text.split_once(['-', '–', ':']) {
        Some((from, to)) => port(from)
            .zip(port(to))
            .filter(|(from, to)| from < to)
            .map(|(from, to)| json!({ "port_range": [format!("{from}:{to}")] })),
        None => port(text).map(|p| json!({ "port": [p] })),
    };
    ports.context(tr!(
        "端口应为 1 到 65535 的数字，或 8000-9000 这样的范围",
        "The port must be a number from 1 to 65535, or a range such as 8000-9000"
    ))
}

fn has_condition(rule: &Value, condition: &Value) -> bool {
    target(rule).is_some() && bare(rule) == *condition
}

/// What a rule matches, as a text to know it by.
pub fn condition_of(rule: &Value) -> String {
    bare(rule).to_string()
}

/// What a rule matches, without its target and what the app adds.
pub(crate) fn bare(rule: &Value) -> Value {
    let mut rule = rule.clone();
    clear_target(&mut rule);
    strip(&mut rule);
    rule
}

/// Takes out the keys of the app's own.
pub(crate) fn strip(rule: &mut Value) {
    if let Some(rule) = rule.as_object_mut() {
        [NOTE, GROUP, UNTIL, OFF, FROM, MARK].iter().for_each(|key| drop(rule.shift_remove(*key)));
    }
}

/// Sets a key of the app's own; an empty text takes it out.
pub(crate) fn write(rule: &mut Value, key: &str, text: &str) {
    match rule.as_object_mut() {
        Some(rule) if text.trim().is_empty() => drop(rule.shift_remove(key)),
        Some(rule) => drop(rule.insert(key.into(), json!(text.trim()))),
        None => {}
    }
}

fn simple(rule: &Value) -> Option<(String, String)> {
    let rule = bare(rule);
    let (kind, value) = rule.as_object().filter(|r| r.len() == 1)?.iter().next()?;
    let value = match value {
        Value::Array(values) if values.len() == 1 => &values[0],
        value => value,
    };
    let value = value.as_str().map(str::to_owned).or(value.as_u64().map(|n| n.to_string()))?;
    match kind.as_str() {
        "port_range" => Some(("port".into(), value.replace(':', "-"))),
        "process_path_regex" => Some(("process_name".into(), app_of(&value)?)),
        kind => KINDS.contains(&kind).then(|| (kind.to_owned(), value)),
    }
}

/// Where the rules that send traffic somewhere begin, after the kernel's own steps.
fn first(rules: &[Value]) -> usize {
    rules.iter().position(|r| target(r).is_some()).unwrap_or(rules.len())
}

/// Where global mode sends everything: the group of that name, or the way through the nodes.
pub fn global(template: &Value) -> Option<String> {
    let mut outbounds = template["outbounds"].as_array().into_iter().flatten();
    let has_own = outbounds.any(|o| o["tag"] == GLOBAL);
    if has_own { Some(GLOBAL.into()) } else { main_way(template) }
}

/// Where the rules send the rest, or when that is the direct way, the first group: people who only let
/// some of the traffic through the nodes still mean those when they ask for a way through them.
pub(crate) fn main_way(config: &Value) -> Option<String> {
    let outbounds = || config["outbounds"].as_array().into_iter().flatten();
    let rest = &config["route"]["final"];
    let is_direct = outbounds().any(|o| o["tag"] == *rest && o["type"] == "direct");
    let group = outbounds().find(|o| is_direct && groups::is_group(o)).map(|o| &o["tag"]);
    group.unwrap_or(rest).as_str().map(str::to_owned)
}

/// Lets the kernel's mode decide before the rules: `direct` and `global` leave them out.
pub fn add_modes(config: &mut Value) -> Result<()> {
    let outbounds =
        config["outbounds"].as_array().context(tr!("模板缺少 outbounds", "The template has no outbounds"))?;
    let direct = outbounds.iter().find(|o| o["type"] == "direct").and_then(|o| o["tag"].as_str().map(str::to_owned));
    let global = global(config);
    // What a locked group takes is left to the rules, which send it there or, before that, elsewhere.
    let is_locked = |r: &&Value| groups::leads_to_locked(outbounds, r);
    let locked: Vec<Value> = rules(config).iter().filter(is_locked).map(bare).collect();
    let rules = rules_mut(config)?;
    let at = first(rules);
    for (mode, target) in [("global", global), ("direct", direct)] {
        if let Some(target) = target {
            let mut rule = json!({ "clash_mode": mode });
            if !locked.is_empty() {
                let others = json!({ "type": "logical", "mode": "or", "rules": locked, "invert": true });
                rule = json!({ "type": "logical", "mode": "and", "rules": [rule, others] });
            }
            set(&mut rule, &target);
            rules.insert(at, rule);
        }
    }
    Ok(())
}

/// The mode a rule is for, when the app added it for one.
pub(crate) fn mode_of(rule: &Value) -> Option<&str> {
    rule["clash_mode"].as_str().or(rule["rules"][0]["clash_mode"].as_str())
}

/// What the rules say of where they came from: an address can be a password.
pub(crate) fn source(from: &str) -> String {
    rule_sets::id(from)
}

/// Lets the rules that came from one address be those of another, which the same provider now has.
/// Whether there were any.
pub fn follow_address(template: &mut Value, old: &str, new: &str) -> Result<bool> {
    let (old, new) = (source(old), source(new));
    let mut any = false;
    for rule in rules_mut(template)?.iter_mut().filter(|r| r[FROM] == old.as_str()) {
        write(rule, FROM, &new);
        any = true;
    }
    Ok(any)
}

/// Gives what [`put_back`] needs.
pub fn remove(template: &mut Value, key: &str) -> Result<String> {
    let index = find(template, key)?;
    let rules = rules_mut(template)?;
    let rule = rules.remove(index);
    let (before, after) = around(rules, index);
    Ok(json!([index, rule, before, after]).to_string())
}

/// The rules beside this place; `null` where there is none.
fn around(rules: &[Value], at: usize) -> (Value, Value) {
    let rule = |at: Option<usize>| at.and_then(|at| rules.get(at)).cloned().unwrap_or_default();
    (rule(at.checked_sub(1)), rule(Some(at)))
}

/// Puts back a rule by what [`remove`] gave: between those it stood between. When these are no longer together, near
/// there, but not in the middle of another group, and rather next to those of its own.
pub fn put_back(template: &mut Value, removed: &str) -> Result<()> {
    let removed = serde_json::from_str(removed).ok().context(tr!("无法撤销", "Cannot undo this"))?;
    let (index, rule, before, after): (usize, Value, Value, Value) = removed;
    let rules = rules_mut(template)?;
    let beside = (before, after);
    let same = (0..=rules.len()).filter(|at| self::around(rules, *at) == beside);
    if let Some(place) = same.min_by_key(|at| at.abs_diff(index)) {
        rules.insert(place, rule);
        return Ok(());
    }
    let group = |at: Option<usize>| at.and_then(|at| rules.get(at)).map(|r| &r[GROUP]).filter(|g| g.is_string());
    let own = Some(&rule[GROUP]).filter(|g| g.is_string());
    let around = |at: usize| (group(at.checked_sub(1)), group(Some(at)));
    let splits = |at: &usize| matches!(around(*at), (Some(a), Some(b)) if a == b && own != Some(a));
    let is_apart = |at: usize| own.is_some() && around(at).0 != own && around(at).1 != own;
    let places = (0..=rules.len()).filter(|at| !splits(at));
    let place = places.min_by_key(|at| (at.abs_diff(index), is_apart(*at))).unwrap_or(rules.len());
    rules.insert(place, rule);
    Ok(())
}

pub fn set_target(template: &mut Value, key: &str, target: &str) -> Result<()> {
    if key == FINAL {
        if target == REJECT {
            bail!(tr!("其他流量不能设为拦截", "Other traffic cannot be blocked"));
        }
        template["route"]["final"] = json!(target);
        return Ok(());
    }
    let index = find(template, key)?;
    set(&mut rules_mut(template)?[index], target);
    Ok(())
}

pub(crate) fn rules(template: &Value) -> &[Value] {
    template["route"]["rules"].as_array().map(Vec::as_slice).unwrap_or_default()
}

pub(crate) fn rules_mut(template: &mut Value) -> Result<&mut Vec<Value>> {
    let route = template["route"].as_object_mut().context(tr!("模板缺少 route", "The template has no route"))?;
    route
        .entry("rules")
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .context(tr!("模板的 route.rules 格式错误", "The route.rules of the template is damaged"))
}

pub(crate) fn key(index: usize, rule: &Value) -> String {
    format!("{index}:{rule}")
}

pub(crate) fn find(template: &Value, wanted: &str) -> Result<usize> {
    let found = rules(template).iter().enumerate().position(|(i, r)| key(i, r) == wanted);
    found.context(tr!("规则已变化，请重试", "The rules have changed. Try again"))
}

pub fn target(rule: &Value) -> Option<String> {
    match rule["action"].as_str().unwrap_or("route") {
        "route" => rule["outbound"].as_str().map(str::to_owned),
        "reject" => Some(REJECT.into()),
        _ => None,
    }
}

fn clear_target(rule: &mut Value) {
    if let Some(rule) = rule.as_object_mut() {
        rule.shift_remove("action");
        rule.shift_remove("outbound");
    }
}

pub(crate) fn set(rule: &mut Value, target: &str) {
    clear_target(rule);
    if target == REJECT {
        rule["action"] = json!("reject");
    } else {
        rule["action"] = json!("route");
        rule["outbound"] = json!(target);
    }
}

/// The host of a pasted address: `https://a.example/path` gives `a.example`.
pub fn domain(text: &str) -> &str {
    let text = text.split_once("://").map_or(text, |(_, rest)| rest);
    let text = text.split(['/', '?', ':']).next().unwrap_or_default();
    text.trim_start_matches("*.").trim_start_matches("+.").trim_start_matches('.')
}

/// The kinds that hold domains, which the kernel compares with the name in small letters.
const DOMAINS: [&str; 3] = ["domain", "domain_suffix", "domain_keyword"];

/// Writes all domains of a template or a rule in small letters: with others the kernel never finds them.
pub fn lower_domains(value: &mut Value) {
    let lower = |value: &mut Value| {
        let lower = value.as_str().filter(|text| text.chars().any(char::is_uppercase)).map(str::to_lowercase);
        lower.into_iter().for_each(|lower| *value = json!(lower));
    };
    match value {
        Value::Object(fields) => {
            for (key, value) in fields {
                match value {
                    Value::Array(all) if DOMAINS.contains(&key.as_str()) => all.iter_mut().for_each(lower),
                    value if DOMAINS.contains(&key.as_str()) => lower(value),
                    value => lower_domains(value),
                }
            }
        }
        Value::Array(all) => all.iter_mut().for_each(lower_domains),
        _ => {}
    }
}

/// The rule in words: `域名 a.example`.
pub fn describe(rule: &Value) -> String {
    let (label, value) = parts(rule);
    if value.is_empty() { label } else { format!("{label} {value}") }
}

/// What a rule matches: the kind in a word, and the value.
fn parts(rule: &Value) -> (String, String) {
    match mode_of(rule) {
        Some("global") => return (tr!("全局模式", "Global mode"), String::new()),
        Some("direct") => return (tr!("直连模式", "Direct mode"), String::new()),
        _ => {}
    }
    if let Some(words) = tailscale::describe(rule).or_else(|| lan::describe(rule)).or_else(|| config::describe(rule)) {
        return (words, String::new());
    }
    let rule = bare(rule);
    let fields = || rule.as_object().into_iter().flatten().filter(|(name, _)| *name != "invert");
    match (fields().count(), fields().next()) {
        (1, Some((field, value))) if rule["invert"] != true => {
            let field = if value[0].as_str().and_then(app_of).is_some() { "process_name" } else { field };
            (label(field), values(field, value))
        }
        _ => (tr!("组合", "Combination"), combined(&rule)),
    }
}

/// Several conditions in one text.
fn combined(rule: &Value) -> String {
    let text = if rule["type"] == "logical" {
        let parts: Vec<String> = rule["rules"].as_array().into_iter().flatten().map(combined).collect();
        parts.join(&if rule["mode"] == "or" { tr!(" 或 ", " or ") } else { tr!(" 且 ", " and ") })
    } else {
        let fields = rule.as_object().into_iter().flatten().filter(|(name, _)| *name != "invert");
        let parts: Vec<String> =
            fields.map(|(name, value)| format!("{} {}", label(name), values(name, value))).collect();
        parts.join(&tr!(" 且 ", " and "))
    };
    if rule["invert"] == true { tr!("非（{text}）", "not ({text})") } else { text }
}

/// The rule of a connection, `rule_set=cn => route(DIRECT)` as the kernel writes it, in the words of
/// [`list`]. One with more to it stays as it is.
pub fn explain(rule: &str) -> String {
    let condition = rule.split(" => ").next().unwrap_or(rule);
    if condition == FINAL {
        return others();
    }
    // What comes from there first: it may go there, too.
    for field in ["inbound", "preferred_by"] {
        if condition.contains(&format!("{field}={}", tailscale::TAG)) {
            return describe(&json!({ (field): [tailscale::TAG] }));
        }
    }
    for (mode, words) in [("global", tr!("全局模式", "Global mode")), ("direct", tr!("直连模式", "Direct mode"))]
    {
        if condition.to_lowercase().starts_with(&format!("(clash_mode={mode} &&")) {
            return words;
        }
    }
    if condition.contains("ip_is_private") && condition.contains("source_") {
        return tr!("设备的线路", "Route of the device");
    }
    // A port's own rule has the port before its condition.
    if let Some((port, own)) = condition.split_once(' ').filter(|(p, _)| p.starts_with("inbound=")) {
        return tr!("{}：{}", "{}: {}", explain(port), explain(own));
    }
    match condition.split_once('=') {
        Some((_, value)) if let Some(app) = app_of(value) => format!("{} {app}", label("process_name")),
        Some((field, value)) if label(field) != field && !value.contains([' ', '(']) => {
            format!("{} {}", label(field), plain(field, value))
        }
        _ => condition.to_owned(),
    }
}

pub(crate) fn label(field: &str) -> String {
    match field {
        "domain" => tr!("完整域名", "Exact domain"),
        "domain_suffix" => tr!("域名", "Domain"),
        "domain_keyword" => tr!("域名包含", "Domain contains"),
        "domain_regex" => tr!("域名正则", "Domain regex"),
        "ip_cidr" => "IP".into(),
        "port" | "port_range" => tr!("端口", "Port"),
        "process_name" => tr!("软件", "App"),
        "process_path" => tr!("软件路径", "App path"),
        "process_path_regex" => tr!("软件正则", "App regex"),
        "source_ip_cidr" => tr!("来源 IP", "Source IP"),
        "source_port" | "source_port_range" => tr!("来源端口", "Source port"),
        "rule_set" => tr!("规则集", "Rule set"),
        "network" => tr!("协议", "Protocol"),
        "inbound" => tr!("代理端口", "Proxy port"),
        other => other.to_owned(),
    }
}

fn values(field: &str, value: &Value) -> String {
    match value {
        Value::Array(items) => {
            let shown: Vec<_> = items.iter().take(SHOWN).map(|v| values(field, v)).collect();
            let rest = if items.len() > SHOWN {
                tr!(" 等 {} 个", " and more ({} in all)", items.len())
            } else {
                String::new()
            };
            shown.join(&tr!("、", ", ")) + &rest
        }
        Value::String(text) => plain(field, text),
        other => other.to_string(),
    }
}

/// A value without what only the kernel needs.
fn plain(field: &str, value: &str) -> String {
    match field {
        // A network of one address is that address.
        "ip_cidr" | "source_ip_cidr" => {
            value.strip_suffix("/32").or(value.strip_suffix("/128")).unwrap_or(value).into()
        }
        "port_range" | "source_port_range" => value.replace(':', "–"),
        "network" => value.to_uppercase(),
        "inbound" => value.strip_prefix(ports::MARK).unwrap_or(value).trim_end_matches(ports::UDP).into(),
        "process_name" => app_of(value).unwrap_or_else(|| value.into()),
        _ => value.into(),
    }
}
