//! The config of Clash and mihomo.

use super::rule::Reader;
use super::{Draft, Group, Rule};
use crate::groups::Choice;
use crate::parse;
use crate::tr;
use anyhow::{Context, Result, bail};
use serde_json::Value;

pub fn read(text: &str) -> Result<Draft> {
    let not_one = tr!("这不是 Clash 或 Surge 的配置", "This is not a Clash or Surge config");
    let doc = parse::yaml(text).ok().context(not_one.clone())?;
    if ["proxies", "proxy-groups", "proxy-providers", "rules"].iter().all(|key| doc.get(key).is_none()) {
        bail!(not_one);
    }

    let mut draft = Draft { nodes: parse::clash_nodes(&doc), ..Draft::default() };
    for (name, provider) in entries(&doc["proxy-providers"]) {
        match address(provider) {
            Some(url) => draft.providers.push((name.clone(), url)),
            None => {
                draft.skip(tr!("订阅 {name}", "Subscription {name}"), tr!("没有下载网址", "it has no download URL"))
            }
        }
    }
    for group in doc["proxy-groups"].as_array().into_iter().flatten() {
        read_group(group, &mut draft);
    }

    let mut reader = Reader::default();
    for (name, provider) in entries(&doc["rule-providers"]) {
        reader.named.extend(address(provider).map(|url| (name.clone(), url)));
    }
    for line in strings(&doc["rules"]) {
        match reader.rule(&line) {
            Ok((condition, policy)) => draft.rules.push(Rule { condition, policy }),
            Err(why) => draft.skip(line, why),
        }
    }
    (draft.sets, draft.rest) = (reader.sets, reader.rest);
    Ok(draft)
}

fn read_group(group: &Value, draft: &mut Draft) {
    let text = |key: &str| group[key].as_str().unwrap_or_default().to_owned();
    let is_on = |key: &str| group[key] == true;
    let (name, kind) = (text("name"), text("type"));
    let choice = match kind.as_str() {
        "select" => Choice::User,
        "url-test" => Choice::Delay,
        "fallback" | "load-balance" | "smart" => {
            draft.skip(
                tr!("策略组 {name} 的类型 {kind}", "Policy group {name} of type {kind}"),
                tr!("改为选延迟最低的节点", "now chooses the node with the lowest delay"),
            );
            Choice::Delay
        }
        _ => {
            return draft.skip(
                tr!("策略组 {name}", "Policy group {name}"),
                tr!("不支持 {kind} 类型", "type {kind} is not supported"),
            );
        }
    };
    if !text("exclude-type").is_empty() {
        draft.skip(
            tr!("策略组 {name} 的 exclude-type", "The exclude-type of policy group {name}"),
            tr!("不支持按类型排除节点，这些节点仍在组里", "nodes cannot be left out by type; they stay in the group"),
        );
    }
    let filter = filter_of(&text("filter"), &text("exclude-filter")).unwrap_or_else(|| {
        draft.skip(
            tr!("策略组 {name} 的节点筛选", "The node filter of policy group {name}"),
            tr!("无法识别，组里会有全部节点", "it makes no sense here; the group holds all nodes"),
        );
        String::new()
    });
    draft.groups.push(Group {
        name,
        choice,
        members: strings(&group["proxies"]),
        providers: strings(&group["use"]),
        all: is_on("include-all") || is_on("include-all-proxies"),
        filter,
    });
}

/// One pattern for the names that `wanted` finds and `left_out` does not; each can be several with a backquote
/// between. `None` when that is no pattern.
fn filter_of(wanted: &str, left_out: &str) -> Option<String> {
    let any = |patterns: &str| patterns.split('`').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("|");
    let (wanted, left_out) = (any(wanted), any(left_out));
    let filter = match (wanted.is_empty(), left_out.is_empty()) {
        (_, true) => wanted,
        (true, false) => format!("^(?!.*(?:{left_out}))"),
        (false, false) => format!("^(?!.*(?:{left_out}))(?=.*(?:{wanted}))"),
    };
    fancy_regex::Regex::new(&filter).is_ok().then_some(filter)
}

fn address(provider: &Value) -> Option<String> {
    provider["url"].as_str().filter(|u| u.starts_with("http")).map(str::to_owned)
}

fn entries(value: &Value) -> impl Iterator<Item = (&String, &Value)> {
    value.as_object().into_iter().flatten()
}

fn strings(value: &Value) -> Vec<String> {
    value.as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_owned)).collect()
}
