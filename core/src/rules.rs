//! The routing rules of the user's template.

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

pub const REJECT: &str = "REJECT";
/// The group that global mode uses, when the template has it.
const GLOBAL: &str = "GLOBAL";
/// The key of the last rule, which takes what no other matched.
const FINAL: &str = "final";

#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    /// Names the rule for a change, and only while the rules stay as they were listed.
    pub key: String,
    pub condition: String,
    /// An outbound's tag, or [`REJECT`].
    pub target: String,
}

/// The rules that send traffic somewhere, in order. The kernel's own steps between them are left out.
pub fn list(template: &Value) -> Vec<Rule> {
    let mut rules: Vec<Rule> = rules(template)
        .iter()
        .enumerate()
        .filter_map(|(i, rule)| Some(Rule { key: key(i, rule), condition: describe(rule), target: target(rule)? }))
        .collect();
    if let Some(target) = template["route"]["final"].as_str() {
        rules.push(Rule { key: FINAL.into(), condition: "其他流量".into(), target: target.into() });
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
    let value = value.trim();
    let value = if kind == "domain_suffix" { domain(value) } else { value };
    if value.is_empty() {
        bail!("请填写规则内容");
    }
    if !matches!(kind, "domain_suffix" | "process_name" | "ip_cidr") {
        bail!("不支持的规则类型：{kind}");
    }
    let mut rule = json!({ kind: [value] });
    let same = |r: &Value| {
        self::target(r).is_some() && {
            let mut r = r.clone();
            clear_target(&mut r);
            r == rule
        }
    };
    let rules = rules_mut(template)?;
    rules.retain(|r| !same(r));
    set(&mut rule, target);
    rules.insert(first(rules), rule);
    Ok(())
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

fn target(rule: &Value) -> Option<String> {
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
fn domain(text: &str) -> &str {
    let text = text.split_once("://").map_or(text, |(_, rest)| rest);
    let text = text.split(['/', '?', ':']).next().unwrap_or_default();
    text.trim_start_matches("*.").trim_start_matches('.')
}

fn describe(rule: &Value) -> String {
    let Some(fields) = rule.as_object() else { return String::new() };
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
