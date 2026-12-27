//! Several changes of the rules and their sets as one: all of them are made, or none.

use crate::rule_groups;
use crate::rule_sets;
use crate::rules::{self, MARK, REJECT, describe, set_target};
use crate::tr;
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use serde_json::{Value, json};

const MOST: usize = 200;
/// The rule that takes the rest has no place among the others.
const FINAL: &str = "final";

/// `id` is that of a rule as [`id`] gives it, before any of the changes.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Change {
    Note {
        id: String,
        note: String,
    },
    Target {
        id: String,
        target: String,
    },
    Match {
        id: String,
        kind: String,
        value: String,
    },
    /// Before another, or behind all others without `before`.
    Move {
        id: String,
        before: Option<String>,
    },
    Group {
        id: String,
        group: String,
    },
    Remove {
        id: String,
    },
    /// Before the others of its group, or before all without one.
    Add {
        kind: String,
        value: String,
        target: String,
        #[serde(default)]
        note: String,
        #[serde(default)]
        group: String,
    },
    DescribeGroup {
        name: String,
        detail: String,
    },
    /// With `url` it is downloaded, with `lines` it is the user's own.
    AddSet {
        name: String,
        url: Option<String>,
        lines: Option<String>,
    },
    SetUrl {
        name: String,
        url: String,
    },
    SetLines {
        name: String,
        lines: String,
    },
    RemoveSet {
        name: String,
    },
}

pub fn read(changes: &Value) -> Result<Vec<Change>> {
    let all = changes.as_array().context(tr!("changes 应为数组", "changes must be an array"))?;
    if all.is_empty() || all.len() > MOST {
        bail!(tr!("一次可以改 1 到 {MOST} 处", "You can make 1 to {MOST} changes at a time"));
    }
    all.iter()
        .enumerate()
        .map(|(i, c)| Change::deserialize(c).with_context(|| tr!("第 {} 项", "Change {}", i + 1)))
        .collect()
}

/// Names a rule by its key, as long as it stays where and what it is.
pub fn id(key: &str) -> String {
    match key.split_once(':') {
        Some((index, rule)) => format!("{index}-{}", &rule_sets::id(rule)[..8]),
        None => key.to_owned(),
    }
}

/// Makes all of them, and tells in words what each did. After an error the template is of no use.
pub fn apply(template: &mut Value, changes: &[Change]) -> Result<Vec<String>> {
    // The place of a rule changes with those before it, so each is marked with its name first.
    for (i, rule) in rules::rules_mut(template)?.iter_mut().enumerate() {
        let id = id(&rules::key(i, rule));
        rule[MARK] = json!(id);
    }
    let one = |(i, change): (usize, &Change)| {
        make(template, change).map(|text| flat(&text)).with_context(|| tr!("第 {} 项", "Change {}", i + 1))
    };
    let told = changes.iter().enumerate().map(one).collect::<Result<Vec<_>>>()?;
    for rule in rules::rules_mut(template)?.iter_mut().filter_map(Value::as_object_mut) {
        rule.shift_remove(MARK);
    }
    Ok(told)
}

fn make(t: &mut Value, change: &Change) -> Result<String> {
    Ok(match change {
        Change::Note { id, note } => {
            let (key, words) = marked(t, id)?;
            rules::edit(t, &key, None, note)?;
            tr!("{words}：备注改为「{note}」", "{words}: note changed to “{note}”")
        }
        Change::Target { id, target } => {
            check_target(t, target)?;
            if id == FINAL {
                let from = t["route"]["final"].as_str().unwrap_or_default().to_owned();
                set_target(t, FINAL, target)?;
                return Ok(tr!("「{}」从 {} 改走 {}", "“{}”: from {} to {}", rules::others(), way(&from), way(target)));
            }
            let (key, words) = marked(t, id)?;
            let from = rules::target(&t["route"]["rules"][rules::find(t, &key)?]).unwrap_or_default();
            set_target(t, &key, target)?;
            tr!("{words}：从 {} 改走 {}", "{words}: from {} to {}", way(&from), way(target))
        }
        Change::Match { id, kind, value } => {
            let (key, words) = marked(t, id)?;
            let index = rules::find(t, &key)?;
            let note = t["route"]["rules"][index][rules::NOTE].as_str().unwrap_or_default().to_owned();
            rules::edit(t, &key, Some((kind, value)), &note)?;
            t["route"]["rules"][index][MARK] = json!(id);
            tr!("{words}：改为「{}」", "{words}: changed to “{}”", describe(&t["route"]["rules"][index]))
        }
        Change::Move { id, before } => {
            let (key, words) = marked(t, id)?;
            let before = before.as_ref().map(|b| marked(t, b)).transpose()?;
            rules::move_before(t, &key, before.as_ref().map(|(key, _)| key.as_str()))?;
            match before {
                Some((_, other)) => tr!("{words}：移到{other}前面", "{words}: moved before {other}"),
                None => tr!("{words}：移到最后", "{words}: moved to the end"),
            }
        }
        Change::Group { id, group } => {
            let (key, words) = marked(t, id)?;
            rule_groups::assign(t, &key, group)?;
            tr!("{words}：移到分组「{}」", "{words}: moved to the group “{}”", group.trim())
        }
        Change::Remove { id } => {
            let (key, words) = marked(t, id)?;
            let from = rules::target(&t["route"]["rules"][rules::find(t, &key)?]).unwrap_or_default();
            rules::remove(t, &key)?;
            tr!("删除{words}（走 {}）", "Delete {words} (goes to {})", way(&from))
        }
        Change::Add { kind, value, target, note, group } => {
            check_target(t, target)?;
            let replaced = rules::with_condition(t, kind, value)?;
            rules::add(t, kind, value, target, note, group.trim())?;
            let words = describe(&rules::make(t, kind, value, target)?);
            let place = if group.trim().is_empty() {
                String::new()
            } else {
                tr!("，分组「{}」", ", group “{}”", group.trim())
            };
            let old = replaced
                .map(|r| tr!("，代替原来走 {} 的同一条", ", replacing the same one that goes to {}", way(&r.target)))
                .unwrap_or_default();
            tr!("添加「{words}」走 {}{place}{old}", "Add “{words}” to {}{place}{old}", way(target))
        }
        Change::DescribeGroup { name, detail } => {
            if rule_groups::list(t).iter().all(|g| g.name != *name) {
                bail!(tr!("没有分组「{name}」", "No group “{name}”"));
            }
            rule_groups::edit(t, name, name, detail)?;
            tr!("分组「{name}」：说明改为「{detail}」", "Group “{name}”: description changed to “{detail}”")
        }
        Change::AddSet { name, url: Some(url), lines: None } => {
            rule_sets::add(t, name, url)?;
            tr!("添加规则集「{name}」，从 {url} 下载", "Add the rule set “{name}”, downloaded from {url}")
        }
        Change::AddSet { name, url: None, lines: Some(lines) } => {
            rule_sets::add_own(t, name, lines)?;
            tr!("添加规则集「{name}」：{}", "Add the rule set “{name}”: {}", listed(lines))
        }
        Change::AddSet { .. } => bail!(tr!("url 和 lines 要写其中一个", "Give either url or lines")),
        Change::SetUrl { name, url } => {
            rule_sets::set_url(t, name, url)?;
            tr!("规则集「{name}」改从 {url} 下载", "Rule set “{name}” is now downloaded from {url}")
        }
        Change::SetLines { name, lines } => {
            rule_sets::edit(t, name, lines)?;
            tr!("规则集「{name}」的内容改为：{}", "Rule set “{name}” now has: {}", listed(lines))
        }
        Change::RemoveSet { name } => {
            rule_sets::remove(t, name)?;
            tr!("删除规则集「{name}」", "Delete the rule set “{name}”")
        }
    })
}

/// The key a rule has now, and the rule in words.
fn marked(template: &Value, id: &str) -> Result<(String, String)> {
    let all = rules::rules(template);
    let index = all.iter().position(|r| r[MARK] == id && rules::target(r).is_some());
    let index = index.with_context(|| {
        tr!(
            "没有规则 {id}，或它已经变化，请重新读取规则",
            "There is no rule {id}, or it has changed. Read the rules again"
        )
    })?;
    Ok((rules::key(index, &all[index]), tr!("「{}」", "“{}”", describe(&all[index]))))
}

fn check_target(template: &Value, target: &str) -> Result<()> {
    let targets = rules::targets(template);
    if targets.iter().any(|t| t == target) {
        return Ok(());
    }
    bail!(tr!("没有「{target}」，可以用的有：{}", "No “{target}”. You can use: {}", targets.join(&tr!("、", ", "))))
}

/// As the window calls it.
fn way(target: &str) -> String {
    match target {
        "DIRECT" => tr!("直连", "Direct"),
        REJECT => tr!("拦截", "Block"),
        other => other.to_owned(),
    }
}

/// All of them: one that is left out would be agreed to unseen.
fn listed(lines: &str) -> String {
    let all = lines.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'));
    all.collect::<Vec<_>>().join(&tr!("、", ", "))
}

/// In one line: a text of others could look like more changes.
fn flat(text: &str) -> String {
    text.split(|c: char| c.is_whitespace() || c.is_control()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}
