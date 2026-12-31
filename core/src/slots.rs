//! Plain rules in files the kernel reads again when they change, so most changes of the rules
//! close no connection.
//!
//! Rules in a row that lead to the same place share a slot: one rule of the config, whose rule set
//! is a file. A few empty slots for each place come first, for rules to come. A change that fits the
//! slots of the running config changes files only; any other gets a config with new slots.
//!
//! The rule sets the user writes have a file each, for the same reason.

use crate::config;
use crate::destination::Destination;
use crate::names;
use crate::rule_sets;
use crate::rules::{REJECT, bare, mode_of, rules, rules_mut, strip, target, targets};
use crate::subscription::write_private;
use crate::tr;
use anyhow::{Context, Result};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const FOLDER: &str = "rules";
/// What the names of slots begin with.
const MARK: &str = "own-";
/// Empty slots for each place. The order of rules counts, so one is not enough for a few in turn.
const SPARE: usize = 2;
/// What a file can hold as the config does.
const KINDS: [&str; 9] = [
    "domain",
    "domain_suffix",
    "domain_keyword",
    "domain_regex",
    "ip_cidr",
    "port",
    "port_range",
    "process_name",
    "process_path_regex",
];

/// The rules of each slot of a config.
#[derive(Debug, Clone, Default)]
pub struct Slots(Vec<Slot>);

#[derive(Debug, Clone)]
struct Slot {
    name: String,
    rules: Vec<Value>,
}

/// A rule of the config: one of its own, or a slot with where it leads.
#[derive(Debug, PartialEq)]
enum Step {
    Fixed(Value),
    Slot(String, Value),
}

/// A rule of the user's: one that stays in the config, or one for a slot with where it leads.
enum Item {
    Fixed(Value),
    Plain(Value, Value),
}

/// Moves the plain rules of `config` to slots: those of `running`, the config in use, when they fit.
pub fn arrange(config: &mut Value, dir: &Path, running: Option<&Value>) -> Result<Slots> {
    let items: Vec<Item> = rules(config).iter().map(item).collect();
    // They come into a config after this, so the running one has them.
    let added = names::steps(config);
    let fitting = running.map(|running| steps(running, &added)).and_then(|steps| Some((fit(&items, &steps)?, steps)));
    let (places, steps) = fitting.unwrap_or_else(|| layout(&items, &targets(config)));

    let named = |step: &Step| match step {
        Step::Slot(name, _) => Some(Slot { name: name.clone(), rules: vec![] }),
        Step::Fixed(_) => None,
    };
    let mut slots: Vec<Option<Slot>> = steps.iter().map(named).collect();
    for (item, place) in items.into_iter().zip(places) {
        if let (Item::Plain(rule, _), Some(slot)) = (item, slots[place].as_mut()) {
            slot.rules.push(rule);
        }
    }
    let mut slots = Slots(slots.into_iter().flatten().collect());

    let dns = config["dns"]["rules"].as_array().cloned().unwrap_or_default();
    *rules_mut(config)? = steps.into_iter().map(rule_of).collect();
    let route = config["route"].as_object_mut().context(tr!("模板缺少 route", "The template has no route"))?;
    // Rules for programs may come to a slot later.
    route.insert("find_process".into(), json!(true));
    let sets = route.entry("rule_set").or_insert_with(|| json!([]));
    let sets = sets
        .as_array_mut()
        .context(tr!("模板的 route.rule_set 格式错误", "The route.rule_set of the template is damaged"))?;
    let local =
        |tag: &str, name: &str| json!({ "type": "local", "tag": tag, "format": "source", "path": file(dir, name) });
    let mut own = vec![];
    for set in sets.iter_mut() {
        if let (Some(tag), Some(rules)) = (set["tag"].as_str(), rule_sets::own_rules(set)) {
            // While it runs, the kernel refuses the first address in a set that DNS rules name. Another file
            // makes it load the config again.
            let is_in_dns = dns.iter().any(|r| rule_sets::names_set(r, tag));
            let has_address = is_in_dns && json!(rules).to_string().contains(r#""ip_cidr""#);
            // A tag may hold any character.
            let name = format!("set-{}{}", rule_sets::id(tag), if has_address { "-ip" } else { "" });
            let file = local(tag, &name);
            own.push(Slot { name, rules: rules.clone() });
            *set = file;
        }
    }
    sets.extend(slots.0.iter().map(|s| local(&s.name, &s.name)));
    slots.0.extend(own);
    Ok(slots)
}

impl Slots {
    pub const EMPTY: Slots = Slots(vec![]);

    /// Whether a rule has this in it. For tests.
    #[doc(hidden)]
    pub fn contains(&self, text: &str) -> bool {
        self.0.iter().any(|s| s.rules.iter().any(|r| r.to_string().contains(text)))
    }

    /// Whether the kernel can read the rules, which it would otherwise leave out without a word.
    pub fn check(&self, dir: &Path, binary: &Path) -> Result<()> {
        let all: Vec<&Value> = self.0.iter().flat_map(|s| &s.rules).collect();
        let candidate = dir.join(FOLDER).join("candidate.json");
        fs::create_dir_all(dir.join(FOLDER))?;
        write_private(&candidate, &content(&all)?)?;
        let result = rule_sets::check(binary, &candidate, "source").context(tr!("配置无效", "Invalid config"));
        let _ = fs::remove_file(candidate);
        result
    }

    /// Writes the files that are not there yet, which no kernel reads.
    pub fn prepare(&self, dir: &Path) -> Result<()> {
        self.0.iter().filter(|s| !file(dir, &s.name).exists()).try_for_each(|s| s.save(dir))
    }

    /// Writes what changed, which the kernel then uses.
    pub fn publish(&self, dir: &Path) -> Result<()> {
        self.0.iter().try_for_each(|s| s.save(dir))
    }

    /// The user's rule behind the rule of a config: the first in its slot that `to` meets. A rule
    /// that is no slot is itself.
    pub fn behind<'a>(&'a self, rule: &'a Value, to: &Destination) -> Option<&'a Value> {
        match slot_name(rule) {
            Some(name) => self.meeting(name, to),
            None => Some(rule),
        }
    }

    /// The same for a rule in the kernel's words, `rule_set=own-1 => route(PROXY)`. The outer
    /// `None` is for a rule that is no slot.
    pub fn explain(&self, rule: &str, to: &Destination) -> Option<Option<&Value>> {
        let name = rule.strip_prefix("rule_set=")?.split(' ').next()?;
        is_slot(name).then(|| self.meeting(name, to))
    }

    fn meeting(&self, name: &str, to: &Destination) -> Option<&Value> {
        let slot = self.0.iter().find(|s| s.name == name)?;
        // One rule needs no look: the kernel knows more than its log says.
        if slot.rules.len() == 1 { slot.rules.first() } else { slot.rules.iter().find(|r| to.meets(r)) }
    }
}

impl Slot {
    fn save(&self, dir: &Path) -> Result<()> {
        let path = file(dir, &self.name);
        let bytes = content(&self.rules)?;
        if fs::read(&path).is_ok_and(|now| now == bytes) {
            return Ok(());
        }
        fs::create_dir_all(dir.join(FOLDER))?;
        write_private(&path, &bytes)
    }
}

fn content(rules: &impl serde::Serialize) -> Result<Vec<u8>> {
    Ok(serde_json::to_vec(&json!({ "version": 3, "rules": serde_json::to_value(rules)? }))?)
}

fn file(dir: &Path, name: &str) -> PathBuf {
    dir.join(FOLDER).join(format!("{name}.json"))
}

fn item(rule: &Value) -> Item {
    let plain = bare(rule);
    let is_plain = plain.as_object().is_some_and(|r| r.len() == 1 && r.keys().all(|k| KINDS.contains(&k.as_str())));
    match target(rule).filter(|_| is_plain) {
        Some(target) => Item::Plain(plain, way(&target)),
        None => {
            let mut rule = rule.clone();
            strip(&mut rule);
            Item::Fixed(rule)
        }
    }
}

fn way(target: &str) -> Value {
    if target == REJECT { json!({ "action": "reject" }) } else { json!({ "action": "route", "outbound": target }) }
}

fn rule_of(step: Step) -> Value {
    match step {
        Step::Fixed(rule) => rule,
        Step::Slot(name, way) => {
            let mut rule = json!({ "rule_set": [name] });
            for (key, value) in way.as_object().into_iter().flatten() {
                rule[key] = value.clone();
            }
            rule
        }
    }
}

fn slot_name(rule: &Value) -> Option<&str> {
    rule["rule_set"][0].as_str().filter(|name| is_slot(name))
}

/// Whether [`layout`] made this name. One of the user's sets may begin like them.
fn is_slot(name: &str) -> bool {
    let parts = name.strip_prefix(MARK).and_then(|rest| rest.split_once('-'));
    parts.is_some_and(|(age, count)| u128::from_str_radix(age, 16).is_ok() && count.parse::<u32>().is_ok())
}

/// The steps of a config that runs, without those the app adds for its own inbounds and those `added` for the
/// user's names.
fn steps(config: &Value, added: &[Value]) -> Vec<Step> {
    let own = rules(config).iter().filter(|r| !config::is_added(r) && !added.contains(r));
    own.map(|r| match (slot_name(r), target(r)) {
        (Some(name), Some(target)) => Step::Slot(name.to_owned(), way(&target)),
        _ => Step::Fixed(r.clone()),
    })
    .collect()
}

/// The step for each item, in their order, when every fixed rule is in its place. The last that
/// can take an item does, which leaves the empty ones before the rules for those to come.
fn fit(items: &[Item], steps: &[Step]) -> Option<Vec<usize>> {
    let mut places = vec![0; items.len()];
    let mut end = steps.len();
    for (i, item) in items.iter().enumerate().rev() {
        let found = steps[..end].iter().rposition(|step| match (item, step) {
            (Item::Plain(_, to), Step::Slot(_, way)) => to == way,
            (Item::Plain(..), Step::Fixed(_)) => true,
            (Item::Fixed(_), step) => matches!(step, Step::Fixed(_)),
        })?;
        end = match (item, &steps[found]) {
            (Item::Plain(..), Step::Slot(..)) => found + 1,
            (Item::Fixed(rule), Step::Fixed(step)) if rule == step => found,
            _ => return None,
        };
        places[i] = found;
    }
    steps[..end].iter().all(|s| matches!(s, Step::Slot(..))).then_some(places)
}

/// New slots for the items, and the step for each.
fn layout(items: &[Item], targets: &[String]) -> (Vec<usize>, Vec<Step>) {
    let age = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
    let mut count = 0;
    let mut slot = |way: Value| {
        count += 1;
        Step::Slot(format!("{MARK}{age:x}-{count}"), way)
    };
    // The kernel's own steps, and the modes that leave the rules out, stay before all rules.
    let is_rule = |item: &Item| match item {
        Item::Plain(..) => true,
        Item::Fixed(rule) => target(rule).is_some() && mode_of(rule).is_none(),
    };
    let first = items.iter().position(is_rule).unwrap_or(items.len());
    let (mut places, mut steps, mut is_open) = (vec![], vec![], false);
    for i in 0..=items.len() {
        if i == first {
            steps.extend((0..SPARE).flat_map(|_| targets).map(|t| slot(way(t))));
            is_open = false;
        }
        match items.get(i) {
            Some(Item::Fixed(rule)) => {
                steps.push(Step::Fixed(rule.clone()));
                is_open = false;
            }
            Some(Item::Plain(_, to)) => {
                let is_same = is_open && matches!(steps.last(), Some(Step::Slot(_, way)) if way == to);
                if !is_same {
                    steps.push(slot(to.clone()));
                }
                is_open = true;
            }
            None => break,
        }
        places.push(steps.len() - 1);
    }
    (places, steps)
}
