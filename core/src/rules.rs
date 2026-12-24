//! The routing rules of the user's template.

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

pub const REJECT: &str = "REJECT";
/// The group that global mode uses, when the template has it.
const GLOBAL: &str = "GLOBAL";
/// The key of the last rule, which takes what no other matched.
const FINAL: &str = "final";
pub const OTHERS: &str = "其他流量";
const KINDS: [&str; 3] = ["domain_suffix", "process_name", "ip_cidr"];

#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    /// Names the rule for a change, and only while the rules stay as they were listed.
    pub key: String,
    pub condition: String,
    /// An outbound's tag, or [`REJECT`].
    pub target: String,
    /// What [`edit`] can change: the kind and the value of a rule as [`add`] makes them.
    pub simple: Option<(String, String)>,
}

/// The rules that send traffic somewhere, in order. The kernel's own steps between them are left out.
pub fn list(template: &Value) -> Vec<Rule> {
    let mut rules: Vec<Rule> = rules(template)
        .iter()
        .enumerate()
        .filter_map(|(i, rule)| {
            Some(Rule { key: key(i, rule), condition: describe(rule), target: target(rule)?, simple: simple(rule) })
        })
        .collect();
    if let Some(target) = template["route"]["final"].as_str() {
        rules.push(Rule { key: FINAL.into(), condition: OTHERS.into(), target: target.into(), simple: None });
    }
    rules
}

/// What a rule can send traffic to.
pub fn targets(template: &Value) -> Vec<String> {
    let outbounds = template["outbounds"].as_array().map(Vec::as_slice).unwrap_or_default();
    let mut targets: Vec<String> = outbounds.iter().filter_map(|o| o["tag"].as_str().map(str::to_owned)).collect();
    targets.push(REJECT.into());
    targets
}

/// Adds a rule before all others, in place of any with the same condition.
pub fn add(template: &mut Value, kind: &str, value: &str, target: &str) -> Result<()> {
    let mut rule = condition(kind, value)?;
    let rules = rules_mut(template)?;
    rules.retain(|r| !has_condition(r, &rule));
    set(&mut rule, target);
    rules.insert(first(rules), rule);
    Ok(())
}

/// Changes what a rule matches; it stays in its place with its target.
pub fn edit(template: &mut Value, key: &str, kind: &str, value: &str) -> Result<()> {
    let index = find(template, key)?;
    let mut rule = condition(kind, value)?;
    let rules = rules_mut(template)?;
    let target = target(&rules[index]).filter(|_| simple(&rules[index]).is_some()).context("这条规则不能在这里修改")?;
    if rules.iter().enumerate().any(|(i, r)| i != index && has_condition(r, &rule)) {
        bail!("已有相同条件的规则");
    }
    set(&mut rule, &target);
    rules[index] = rule;
    Ok(())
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

fn condition(kind: &str, value: &str) -> Result<Value> {
    let value = value.trim();
    let value = if kind == "domain_suffix" { domain(value) } else { value };
    if value.is_empty() {
        bail!("请填写规则内容");
    }
    if !KINDS.contains(&kind) {
        bail!("不支持的规则类型：{kind}");
    }
    Ok(json!({ kind: [value] }))
}

fn has_condition(rule: &Value, condition: &Value) -> bool {
    target(rule).is_some() && {
        let mut rule = rule.clone();
        clear_target(&mut rule);
        rule == *condition
    }
}

fn simple(rule: &Value) -> Option<(String, String)> {
    let mut rule = rule.clone();
    clear_target(&mut rule);
    let (kind, value) = rule.as_object().filter(|r| r.len() == 1)?.iter().next()?;
    let value = match value {
        Value::Array(values) if values.len() == 1 => values[0].as_str(),
        value => value.as_str(),
    };
    KINDS.contains(&kind.as_str()).then(|| Some((kind.clone(), value?.to_owned())))?
}

/// Where the rules that send traffic somewhere begin, after the kernel's own steps.
fn first(rules: &[Value]) -> usize {
    rules.iter().position(|r| target(r).is_some()).unwrap_or(rules.len())
}

/// Lets the kernel's mode decide before the rules: `direct` and `global` leave them out.
pub fn add_modes(config: &mut Value) -> Result<()> {
    let outbounds = config["outbounds"].as_array().context("模板缺少 outbounds")?;
    let direct = outbounds.iter().find(|o| o["type"] == "direct").map(|o| o["tag"].clone());
    let has_global = outbounds.iter().any(|o| o["tag"] == GLOBAL);
    let global = if has_global { json!(GLOBAL) } else { config["route"]["final"].clone() };
    let rules = rules_mut(config)?;
    let at = first(rules);
    for (mode, target) in [("global", Some(global)), ("direct", direct)] {
        if let Some(target) = target.filter(Value::is_string) {
            rules.insert(at, json!({ "clash_mode": mode, "action": "route", "outbound": target }));
        }
    }
    Ok(())
}

pub fn remove(template: &mut Value, key: &str) -> Result<()> {
    let index = find(template, key)?;
    rules_mut(template)?.remove(index);
    Ok(())
}

/// Puts back a rule that was removed, where its key says it was.
pub fn put_back(template: &mut Value, key: &str) -> Result<()> {
    let removed = key.split_once(':').and_then(|(i, rule)| Some((i.parse().ok()?, serde_json::from_str(rule).ok()?)));
    let (index, rule): (usize, Value) = removed.context("无法撤销")?;
    let rules = rules_mut(template)?;
    rules.insert(index.min(rules.len()), rule);
    Ok(())
}

pub fn set_target(template: &mut Value, key: &str, target: &str) -> Result<()> {
    if key == FINAL {
        if target == REJECT {
            bail!("其他流量不能设为拦截");
        }
        template["route"]["final"] = json!(target);
        return Ok(());
    }
    let index = find(template, key)?;
    set(&mut rules_mut(template)?[index], target);
    Ok(())
}

fn rules(template: &Value) -> &[Value] {
    template["route"]["rules"].as_array().map(Vec::as_slice).unwrap_or_default()
}

fn rules_mut(template: &mut Value) -> Result<&mut Vec<Value>> {
    let route = template["route"].as_object_mut().context("模板缺少 route")?;
    route.entry("rules").or_insert_with(|| json!([])).as_array_mut().context("模板的 route.rules 格式错误")
}

fn key(index: usize, rule: &Value) -> String {
    format!("{index}:{rule}")
}

fn find(template: &Value, wanted: &str) -> Result<usize> {
    let found = rules(template).iter().enumerate().position(|(i, r)| key(i, r) == wanted);
    found.context("规则已变化，请重试")
}

pub(crate) fn target(rule: &Value) -> Option<String> {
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

fn set(rule: &mut Value, target: &str) {
    clear_target(rule);
    if target == REJECT {
        rule["action"] = json!("reject");
    } else {
        rule["action"] = json!("route");
        rule["outbound"] = json!(target);
    }
}

/// The host of a pasted address: `https://a.example/path` gives `a.example`.
pub(crate) fn domain(text: &str) -> &str {
    let text = text.split_once("://").map_or(text, |(_, rest)| rest);
    let text = text.split(['/', '?', ':']).next().unwrap_or_default();
    text.trim_start_matches("*.").trim_start_matches('.')
}

pub(crate) fn describe(rule: &Value) -> String {
    let Some(fields) = rule.as_object() else { return String::new() };
    match rule["clash_mode"].as_str() {
        Some("global") => return "全局模式".into(),
        Some("direct") => return "直连模式".into(),
        _ => {}
    }
    let text = if rule["type"] == "logical" {
        let parts: Vec<String> = rule["rules"].as_array().into_iter().flatten().map(describe).collect();
        parts.join(if rule["mode"] == "or" { " 或 " } else { " 且 " })
    } else {
        let parts: Vec<String> = fields
            .iter()
            .filter(|(name, _)| !matches!(name.as_str(), "action" | "outbound" | "invert" | "type"))
            .map(|(name, value)| format!("{} {}", label(name), values(value)))
            .collect();
        parts.join(" 且 ")
    };
    if rule["invert"] == true { format!("非（{text}）") } else { text }
}

/// The rule of a connection, `rule_set=cn => route(DIRECT)` as the kernel writes it, in the words of
/// [`list`]. One with more to it stays as it is.
pub fn explain(rule: &str) -> String {
    let condition = rule.split(" => ").next().unwrap_or(rule);
    if condition == FINAL {
        return OTHERS.into();
    }
    match condition.split_once('=') {
        Some((field, value)) if label(field) != field && !value.contains([' ', '(']) => {
            format!("{} {value}", label(field))
        }
        _ => condition.to_owned(),
    }
}

fn label(field: &str) -> &str {
    match field {
        "domain" => "域名",
        "domain_suffix" => "域名后缀",
        "domain_keyword" => "域名包含",
        "domain_regex" => "域名匹配",
        "ip_cidr" => "IP",
        "port" | "port_range" => "端口",
        "process_name" => "进程",
        "process_path_regex" => "进程路径匹配",
        "rule_set" => "规则集",
        "network" => "协议",
        other => other,
    }
}

fn values(value: &Value) -> String {
    match value {
        Value::Array(items) => items.iter().map(values).collect::<Vec<_>>().join("、"),
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}
