//! Several changes of the rules and their sets as one: all of them are made, or none.

use crate::rule_groups;
use crate::rule_sets;
use crate::rules::{self, MARK, REJECT, describe, set_target};
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use serde_json::{Value, json};

const MOST: usize = 200;
/// The rule that takes the rest has no place among the others.
const FINAL: &str = "final";
/// How many lines of a set are told of.
const SHOWN: usize = 5;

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
    let all = changes.as_array().context("changes 应为数组")?;
    if all.is_empty() || all.len() > MOST {
        bail!("一次可以改 1 到 {MOST} 处");
    }
    all.iter().enumerate().map(|(i, c)| Change::deserialize(c).with_context(|| format!("第 {} 项", i + 1))).collect()
}

/// Names a rule by its key, as long as it stays where and what it is.
pub fn id(key: &str) -> String {
    match key.split_once(':') {
        Some((index, rule)) => format!("{index}-{}", &rule_sets::id(rule)[..8]),
        None => key.to_owned(),
    }
}

/// Whether the kernel has to load its config anew for them, which ends all connections.
pub fn reloads(changes: &[Change]) -> bool {
    changes.iter().any(|c| matches!(c, Change::AddSet { .. } | Change::SetUrl { .. } | Change::RemoveSet { .. }))
}

/// Makes all of them, and tells in words what each did. After an error the template is of no use.
pub fn apply(template: &mut Value, changes: &[Change]) -> Result<Vec<String>> {
    // The place of a rule changes with those before it, so each is marked with its name first.
    for (i, rule) in rules::rules_mut(template)?.iter_mut().enumerate() {
        let id = id(&rules::key(i, rule));
        rule[MARK] = json!(id);
    }
    let one = |(i, change): (usize, &Change)| make(template, change).with_context(|| format!("第 {} 项", i + 1));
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
            format!("{words}：备注改为「{note}」")
        }
        Change::Target { id, target } => {
            check_target(t, target)?;
            if id == FINAL {
                let from = t["route"]["final"].as_str().unwrap_or_default().to_owned();
                set_target(t, FINAL, target)?;
                return Ok(format!("「{}」从 {} 改走 {}", rules::OTHERS, way(&from), way(target)));
            }
            let (key, words) = marked(t, id)?;
            let from = rules::target(&t["route"]["rules"][rules::find(t, &key)?]).unwrap_or_default();
            set_target(t, &key, target)?;
            format!("{words}：从 {} 改走 {}", way(&from), way(target))
        }
        Change::Match { id, kind, value } => {
            let (key, words) = marked(t, id)?;
            let index = rules::find(t, &key)?;
            let note = t["route"]["rules"][index][rules::NOTE].as_str().unwrap_or_default().to_owned();
            rules::edit(t, &key, Some((kind, value)), &note)?;
            t["route"]["rules"][index][MARK] = json!(id);
            format!("{words}：改为「{}」", describe(&t["route"]["rules"][index]))
        }
        Change::Move { id, before } => {
            let (key, words) = marked(t, id)?;
            let before = before.as_ref().map(|b| marked(t, b)).transpose()?;
            rules::move_before(t, &key, before.as_ref().map(|(key, _)| key.as_str()))?;
            match before {
                Some((_, other)) => format!("{words}：移到{other}前面"),
                None => format!("{words}：移到最后"),
            }
        }
        Change::Group { id, group } => {
            let (key, words) = marked(t, id)?;
            rule_groups::assign(t, &key, group)?;
            format!("{words}：移到分组「{}」", group.trim())
        }
        Change::Remove { id } => {
            let (key, words) = marked(t, id)?;
            let from = rules::target(&t["route"]["rules"][rules::find(t, &key)?]).unwrap_or_default();
            rules::remove(t, &key)?;
            format!("删除{words}（走 {}）", way(&from))
        }
        Change::Add { kind, value, target, note, group } => {
            check_target(t, target)?;
            let replaced = rules::with_condition(t, kind, value)?;
            rules::add(t, kind, value, target, note, group.trim())?;
            let words = describe(&rules::make(t, kind, value, target)?);
            let place =
                if group.trim().is_empty() { String::new() } else { format!("，分组「{}」", group.trim()) };
            let old = replaced.map(|r| format!("，代替原来走 {} 的同一条", way(&r.target))).unwrap_or_default();
            format!("添加「{words}」走 {}{place}{old}", way(target))
        }
        Change::DescribeGroup { name, detail } => {
            if rule_groups::list(t).iter().all(|g| g.name != *name) {
                bail!("没有分组「{name}」");
            }
            rule_groups::edit(t, name, name, detail)?;
            format!("分组「{name}」：说明改为「{detail}」")
        }
        Change::AddSet { name, url: Some(url), lines: None } => {
            rule_sets::add(t, name, url)?;
            format!("添加规则集「{name}」，从 {url} 下载")
        }
        Change::AddSet { name, url: None, lines: Some(lines) } => {
            rule_sets::add_own(t, name, lines)?;
            format!("添加规则集「{name}」：{}", some(lines))
        }
        Change::AddSet { .. } => bail!("url 和 lines 要写其中一个"),
        Change::SetUrl { name, url } => {
            rule_sets::set_url(t, name, url)?;
            format!("规则集「{name}」改从 {url} 下载")
        }
        Change::SetLines { name, lines } => {
            rule_sets::edit(t, name, lines)?;
            format!("规则集「{name}」的内容改为：{}", some(lines))
        }
        Change::RemoveSet { name } => {
            rule_sets::remove(t, name)?;
            format!("删除规则集「{name}」")
        }
    })
}

/// The key a rule has now, and the rule in words.
fn marked(template: &Value, id: &str) -> Result<(String, String)> {
    let all = rules::rules(template);
    let index = all.iter().position(|r| r[MARK] == id && rules::target(r).is_some());
    let index = index.with_context(|| format!("没有规则 {id}，或它已经变化，请重新读取规则"))?;
    Ok((rules::key(index, &all[index]), format!("「{}」", describe(&all[index]))))
}

fn check_target(template: &Value, target: &str) -> Result<()> {
    let targets = rules::targets(template);
    if targets.iter().any(|t| t == target) {
        return Ok(());
    }
    bail!("没有「{target}」，可以用的有：{}", targets.join("、"))
}

/// As the window calls it.
fn way(target: &str) -> &str {
    match target {
        "DIRECT" => "直连",
        REJECT => "拦截",
        other => other,
    }
}

fn some(lines: &str) -> String {
    let all: Vec<&str> = lines.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    let rest = if all.len() > SHOWN { format!(" 等 {} 行", all.len()) } else { String::new() };
    all.iter().take(SHOWN).copied().collect::<Vec<_>>().join("、") + &rest
}
