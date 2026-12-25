//! The config of Clash and mihomo.

use super::rule::Reader;
use super::{Draft, Group, Rule};
use crate::groups::Choice;
use crate::parse;
use anyhow::{Context, Result, bail};
use serde_json::Value;

pub fn read(text: &str) -> Result<Draft> {
    let not_one = "这不是 Clash 或 Surge 的配置";
    let mut doc: serde_yaml_ng::Value = serde_yaml_ng::from_str(text).ok().context(not_one)?;
    doc.apply_merge()?;
    let doc = serde_json::to_value(doc)?;
    if ["proxies", "proxy-groups", "proxy-providers", "rules"].iter().all(|key| doc.get(key).is_none()) {
        bail!(not_one);
    }

    let mut draft = Draft { nodes: parse::clash_nodes(&doc), ..Draft::default() };
    for (name, provider) in entries(&doc["proxy-providers"]) {
        match address(provider) {
            Some(url) => draft.providers.push((name.clone(), url)),
            None => draft.skip(format!("订阅 {name}"), "没有下载网址"),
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
            draft.skip(format!("策略组 {name} 的类型 {kind}"), "改为选延迟最低的节点");
            Choice::Delay
        }
        _ => return draft.skip(format!("策略组 {name}"), format!("不支持 {kind} 类型")),
    };
    draft.groups.push(Group {
        name,
        choice,
        members: strings(&group["proxies"]),
        providers: strings(&group["use"]),
        all: is_on("include-all") || is_on("include-all-proxies"),
        filter: text("filter"),
    });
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
