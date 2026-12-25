//! The policy groups of the user's template: what each holds, and changing them.

use crate::config;
use crate::devices;
use crate::networks;
use crate::options;
use crate::ports;
use crate::rules::{REJECT, rules, target};
use crate::subscription::Subscription;
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::collections::HashMap;

/// The group that global mode uses, by its name.
const GLOBAL: &str = "GLOBAL";
/// What stands before the name of a node in its tag.
const NODE_MARK: &str = " / ";
/// The keys that name an outbound, wherever they are.
const REFERENCES: [&str; 4] = ["outbound", "detour", "download_detour", "default"];
/// The key of the app's own that marks a group for the fastest download, which the app chooses.
const PICK: &str = "pick";
/// What only a group that chooses by itself has.
const AUTOMATIC: [&str; 4] = ["url", "interval", "tolerance", "idle_timeout"];

#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub name: String,
    pub choice: Choice,
    /// Other groups and the direct way, which come before the nodes.
    pub members: Vec<String>,
    pub nodes: Option<Nodes>,
}

/// Who chooses the member of a group.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Choice {
    User,
    /// The kernel, by the shortest delay.
    Delay,
    /// The app, by the fastest download.
    Speed,
}

/// Which nodes a group holds.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Nodes {
    /// A pattern for their names, or empty for all.
    pub filter: String,
    /// The names of their subscriptions, or empty for all.
    pub subscriptions: Vec<String>,
    /// The countries they come out in, as two letters each, or empty for all.
    pub countries: Vec<String>,
}

/// The country each node was found to come out in, by its tag.
pub type Places = HashMap<String, String>;

pub fn list(template: &Value) -> Vec<Group> {
    outbounds(template)
        .iter()
        .filter(|o| is_group(o))
        .map(|o| Group {
            name: tag(o).to_owned(),
            choice: match (o["type"].as_str(), o[PICK].as_str()) {
                (Some("urltest"), _) => Choice::Delay,
                (_, Some("speed")) => Choice::Speed,
                _ => Choice::User,
            },
            members: strings(&o["outbounds"]),
            nodes: o.get("nodes").map(|n| Nodes {
                filter: n["filter"].as_str().unwrap_or_default().to_owned(),
                subscriptions: strings(&n["subscriptions"]),
                countries: strings(&n["countries"]),
            }),
        })
        .collect()
}

/// What a group can hold besides nodes: the direct way, and the other groups.
pub fn choices(template: &Value) -> Vec<String> {
    outbounds(template).iter().map(|o| tag(o).to_owned()).collect()
}

/// Puts `group` in the place of the one named `old`, or after all others without it. What names
/// the old one then names the new one.
pub fn save(template: &mut Value, old: Option<&str>, group: &Group) -> Result<()> {
    let name = group.name.trim();
    check_name(template, old, name)?;
    if group.members.is_empty() && group.nodes.is_none() {
        bail!("请选择至少一个成员，或者包含节点");
    }
    let known = choices(template);
    if let Some(unknown) = group.members.iter().find(|m| !known.contains(m)) {
        bail!("没有策略组「{unknown}」");
    }

    let test = options::read_test(template);
    let index = old.map(|old| find(template, old)).transpose()?;
    let mut outbound = index.map_or_else(
        || json!({ "type": "", "tag": name, "interrupt_exist_connections": true }),
        |i| template["outbounds"][i].clone(),
    );
    let fields = outbound.as_object_mut().context("策略组格式错误")?;
    fields.insert("type".into(), json!(if group.choice == Choice::Delay { "urltest" } else { "selector" }));
    match group.choice {
        Choice::Speed => drop(fields.insert(PICK.into(), json!("speed"))),
        _ => drop(fields.shift_remove(PICK)),
    }
    fields.insert("outbounds".into(), json!(group.members));
    match &group.nodes {
        Some(nodes) => drop(fields.insert("nodes".into(), selection(nodes))),
        None => drop(fields.shift_remove("nodes")),
    }
    // The member it names may be gone.
    fields.shift_remove("default");
    if group.choice != Choice::Delay {
        AUTOMATIC.iter().for_each(|key| drop(fields.shift_remove(*key)));
    }
    let all = template["outbounds"].as_array_mut().context("模板缺少 outbounds")?;
    match index {
        Some(i) => all[i] = outbound,
        None => all.push(outbound),
    }
    if group.choice == Choice::Delay {
        options::write_test(template, &test)?;
    }
    if let Some(old) = old.filter(|old| *old != name) {
        rename(template, old, name);
    }
    check_circle(template, name)
}

/// Lets these groups hold all nodes too, after what they have. One that holds some keeps to those.
pub fn add_nodes(template: &mut Value, names: &[String]) -> Result<()> {
    for name in names {
        let index = find(template, name)?;
        let group = template["outbounds"][index].as_object_mut().context("策略组格式错误")?;
        group.entry("nodes").or_insert_with(|| selection(&Nodes::default()));
    }
    Ok(())
}

/// Removes a group that nothing uses.
pub fn remove(template: &mut Value, name: &str) -> Result<()> {
    let index = find(template, name)?;
    if name == GLOBAL {
        bail!("「全局代理」模式使用这个策略组，不能删除");
    }
    let uses = uses(template, name);
    if !uses.is_empty() {
        bail!("还有{}在使用「{name}」，改走其他策略组后才能删除", uses.join("、"));
    }
    template["outbounds"].as_array_mut().context("模板缺少 outbounds")?.remove(index);
    Ok(())
}

/// Takes out what only the app knows: the kernel refuses it.
pub(crate) fn strip(outbound: &mut Value) {
    if let Some(fields) = outbound.as_object_mut() {
        fields.shift_remove(PICK);
        // The kernel changes the fastest node often. That is no reason to break a download on the one before,
        // which still works as a rule; the app closes what is left on a dead one.
        if fields.get("type").is_some_and(|t| t == "urltest") {
            fields.shift_remove("interrupt_exist_connections");
        }
    }
}

/// Whether the countries of the nodes decide what any group holds.
pub fn uses_countries(template: &Value) -> bool {
    list(template).iter().any(|g| g.nodes.as_ref().is_some_and(|n| !n.countries.is_empty()))
}

/// Puts the nodes of the countries that groups ask for in the place of these. A node whose country is
/// not known is in none.
pub fn place(template: &mut Value, places: &Places) {
    for group in template["outbounds"].as_array_mut().into_iter().flatten() {
        if let Some(nodes) = group.get_mut("nodes") {
            place_in(nodes, places);
        }
    }
}

fn place_in(selection: &mut Value, places: &Places) {
    let countries = strings(&selection["countries"]);
    if let Some(selection) = selection.as_object_mut().filter(|_| !countries.is_empty()) {
        let there: Vec<&String> = places.iter().filter(|(_, c)| countries.contains(c)).map(|(tag, _)| tag).collect();
        selection.shift_remove("countries");
        selection.insert("placed".into(), json!(there));
    }
}

/// The names of the nodes a group would hold.
pub fn preview(subscriptions: &[Subscription], nodes: &Nodes, places: &Places) -> Result<Vec<String>> {
    let mut selection = selection(nodes);
    place_in(&mut selection, places);
    config::matching(subscriptions, &selection).context("筛选条件不是有效的正则表达式")
}

/// Follows a subscription's new name; whether a group or a port named the old one.
pub fn rename_subscription(template: &mut Value, old: &str, new: &str) -> bool {
    let mut any = ports::rename_subscription(template, old, new);
    any |= devices::rename_subscription(template, old, new);
    any |= networks::rename_subscription(template, old, new);
    for group in template["outbounds"].as_array_mut().into_iter().flatten() {
        let Some(names) = group.get_mut("nodes").and_then(|n| n.get_mut("subscriptions")) else { continue };
        for name in names.as_array_mut().into_iter().flatten().filter(|n| *n == old) {
            *name = json!(new);
            any = true;
        }
    }
    any
}

fn check_name(template: &Value, old: Option<&str>, name: &str) -> Result<()> {
    if name.is_empty() {
        bail!("请填写策略组名称");
    }
    if name == REJECT || name == config::EMPTY_GROUP || name.contains(NODE_MARK) {
        bail!("不能使用这个名称：{name}");
    }
    if old == Some(name) {
        return Ok(());
    }
    if old == Some(GLOBAL) {
        bail!("「全局代理」模式使用这个策略组，不能改名");
    }
    if choices(template).iter().any(|c| c == name) {
        bail!("已有同名策略组：{name}");
    }
    Ok(())
}

/// The kernel does not start with groups that lead back to themselves.
fn check_circle(template: &Value, name: &str) -> Result<()> {
    let groups = list(template);
    let mut path = vec![(name, 0)];
    while let Some((at, next)) = path.pop() {
        let member = groups.iter().find(|g| g.name == at).and_then(|g| g.members.get(next));
        let Some(member) = member else { continue };
        path.push((at, next + 1));
        if member == name {
            let way: Vec<&str> = path.iter().map(|(n, _)| *n).chain([name]).collect();
            bail!("策略组不能互相包含：{}", way.join(" → "));
        }
        if !path.iter().any(|(n, _)| n == member) {
            path.push((member, 0));
        }
    }
    Ok(())
}

/// What leads to a group, in words.
fn uses(template: &Value, name: &str) -> Vec<String> {
    let mut uses = vec![];
    let count = rules(template).iter().filter(|r| target(r).as_deref() == Some(name)).count();
    if count > 0 {
        uses.push(format!(" {count} 条规则"));
    }
    if template["route"]["final"] == name {
        uses.push("「其他流量」".into());
    }
    let holders = list(template).into_iter().filter(|g| g.members.iter().any(|m| m == name));
    uses.extend(holders.map(|g| format!("策略组「{}」", g.name)));
    let ports = ports::list(template).into_iter().filter(|p| p.uses(name));
    uses.extend(ports.map(|p| format!("端口 {} ", p.port)));
    let devices = devices::list(template).into_iter().filter(|d| d.outbound == name);
    uses.extend(devices.map(|d| format!("设备「{}」", if d.name.is_empty() { d.key } else { d.name })));
    let networks = networks::list(template).into_iter().filter(|n| n.outbound == name);
    uses.extend(networks.map(|n| format!("网络「{}」", n.name)));
    if named_in(&template["dns"], name) {
        uses.push(" DNS ".into());
    }
    if named_in(&template["http_clients"], name) || named_in(&template["route"]["rule_set"], name) {
        uses.push("规则集下载".into());
    }
    uses
}

fn named_in(value: &Value, name: &str) -> bool {
    match value {
        Value::Object(fields) => {
            fields.iter().any(|(key, v)| (REFERENCES.contains(&key.as_str()) && v == name) || named_in(v, name))
        }
        Value::Array(items) => items.iter().any(|v| named_in(v, name)),
        _ => false,
    }
}

fn rename(template: &mut Value, old: &str, new: &str) {
    for outbound in template["outbounds"].as_array_mut().into_iter().flatten() {
        if outbound["tag"] == old {
            outbound["tag"] = json!(new);
        }
        for member in outbound.get_mut("outbounds").and_then(Value::as_array_mut).into_iter().flatten() {
            if member == old {
                *member = json!(new);
            }
        }
    }
    if template["route"]["final"] == old {
        template["route"]["final"] = json!(new);
    }
    rename_in(template, old, new);
}

fn rename_in(value: &mut Value, old: &str, new: &str) {
    match value {
        Value::Object(fields) => {
            for (key, v) in fields.iter_mut() {
                if REFERENCES.contains(&key.as_str()) && v == old {
                    *v = json!(new);
                } else {
                    rename_in(v, old, new);
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|v| rename_in(v, old, new)),
        _ => {}
    }
}

fn selection(nodes: &Nodes) -> Value {
    let mut selection = json!({});
    if !nodes.filter.is_empty() {
        selection["filter"] = json!(nodes.filter);
    }
    if !nodes.subscriptions.is_empty() {
        selection["subscriptions"] = json!(nodes.subscriptions);
    }
    if !nodes.countries.is_empty() {
        selection["countries"] = json!(nodes.countries);
    }
    selection
}

fn outbounds(template: &Value) -> &[Value] {
    template["outbounds"].as_array().map(Vec::as_slice).unwrap_or_default()
}

fn find(template: &Value, name: &str) -> Result<usize> {
    let found = outbounds(template).iter().position(|o| is_group(o) && tag(o) == name);
    found.with_context(|| format!("没有策略组「{name}」"))
}

pub(crate) fn is_group(outbound: &Value) -> bool {
    outbound["type"] == "selector" || outbound["type"] == "urltest"
}

fn tag(outbound: &Value) -> &str {
    outbound["tag"].as_str().unwrap_or_default()
}

fn strings(value: &Value) -> Vec<String> {
    value.as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_owned)).collect()
}
