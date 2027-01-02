//! The policy groups of the user's template: what each holds, and changing them.

use crate::config;
use crate::devices;
use crate::networks;
use crate::options;
use crate::ports;
use crate::rules::{REJECT, rules, target};
use crate::subscription::Subscription;
use crate::tailscale;
use crate::tr;
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::collections::HashMap;

/// The group that global mode uses, by its name.
const GLOBAL: &str = "GLOBAL";
/// What stands before the name of a node in its tag.
const NODE_MARK: &str = " / ";
/// The keys that name an outbound, wherever they are.
const REFERENCES: [&str; 5] = ["outbound", "detour", "download_detour", "default", FIRST];
/// The key of the app's own that marks a group for the fastest download, which the app chooses.
const PICK: &str = "pick";
/// The key of a group whose traffic never goes directly.
const LOCKED: &str = "locked";
/// The key of the node a group starts with, by its tag, among what says which nodes it holds.
const FIRST: &str = "first";
/// What only a group that chooses by itself has.
const AUTOMATIC: [&str; 4] = ["url", "interval", "tolerance", "idle_timeout"];

#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub name: String,
    pub choice: Choice,
    /// Other groups and the direct way, which come before the nodes.
    pub members: Vec<String>,
    pub nodes: Option<Nodes>,
    /// Whether its traffic only ever goes through a node, whatever the mode, or nowhere.
    pub locked: bool,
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
    /// The services that all have to take visitors from there, or empty for any.
    pub services: Vec<String>,
}

/// Where a node was found to come out, and the services that take visitors from there.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Place {
    /// Two letters.
    pub country: String,
    pub services: Vec<String>,
}

/// By the tag of the node.
pub type Places = HashMap<String, Place>;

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
                services: strings(&n["services"]),
            }),
            locked: is_locked(o),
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
        bail!(tr!("请选择至少一个成员，或者包含节点", "Select at least one member, or include nodes"));
    }
    let known = choices(template);
    if let Some(unknown) = group.members.iter().find(|m| !known.contains(m)) {
        bail!(tr!("没有策略组「{unknown}」", "No policy group “{unknown}”"));
    }

    let test = options::read_test(template);
    let index = old.map(|old| find(template, old)).transpose()?;
    let mut outbound = index.map_or_else(
        || json!({ "type": "", "tag": name, "interrupt_exist_connections": true }),
        |i| template["outbounds"][i].clone(),
    );
    let fields = outbound.as_object_mut().context(tr!("策略组格式错误", "The policy group is damaged"))?;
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
    if group.locked {
        fields.insert(LOCKED.into(), json!(true));
    } else {
        fields.shift_remove(LOCKED);
    }
    // The member it names may be gone.
    fields.shift_remove("default");
    if group.choice != Choice::Delay {
        AUTOMATIC.iter().for_each(|key| drop(fields.shift_remove(*key)));
    }
    let all =
        template["outbounds"].as_array_mut().context(tr!("模板缺少 outbounds", "The template has no outbounds"))?;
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

/// Has a group whose member the user chooses start with this node, and with others when it is gone, not with the
/// members that are no nodes. Until the user changes the group.
pub(crate) fn start_with(template: &mut Value, name: &str, node: &str) -> Result<()> {
    let index = find(template, name)?;
    if let Some(nodes) = template["outbounds"][index].get_mut("nodes").and_then(Value::as_object_mut) {
        nodes.insert(FIRST.into(), json!(node));
    }
    Ok(())
}

/// Whether it still starts the way [`start_with`] had it.
pub(crate) fn has_start(template: &Value, name: &str) -> bool {
    find(template, name).is_ok_and(|index| !template["outbounds"][index]["nodes"][FIRST].is_null())
}

/// Lets these groups hold all nodes too, after what they have. One that holds some keeps to those.
pub fn add_nodes(template: &mut Value, names: &[String]) -> Result<()> {
    for name in names {
        let index = find(template, name)?;
        let group = template["outbounds"][index]
            .as_object_mut()
            .context(tr!("策略组格式错误", "The policy group is damaged"))?;
        group.entry("nodes").or_insert_with(|| selection(&Nodes::default()));
    }
    Ok(())
}

/// Removes a group that nothing uses.
pub fn remove(template: &mut Value, name: &str) -> Result<()> {
    let index = find(template, name)?;
    if name == GLOBAL {
        bail!(tr!(
            "「全局代理」模式使用这个策略组，不能删除",
            "The “Global” mode uses this policy group, so it cannot be deleted"
        ));
    }
    let uses = uses(template, name);
    if !uses.is_empty() {
        bail!(tr!(
            "还有{}在使用「{name}」，改走其他策略组后才能删除",
            "“{name}” is still used by {}. Give them another policy group before you delete it",
            uses.join(&tr!("、", ", "))
        ));
    }
    template["outbounds"]
        .as_array_mut()
        .context(tr!("模板缺少 outbounds", "The template has no outbounds"))?
        .remove(index);
    Ok(())
}

fn is_locked(outbound: &Value) -> bool {
    outbound[LOCKED] == true
}

/// The names of the groups that are locked.
pub(crate) fn locked(template: &Value) -> Vec<String> {
    outbounds(template).iter().filter(|o| is_locked(o)).map(|o| tag(o).to_owned()).collect()
}

/// Whether a rule leads to a group that is locked.
pub(crate) fn leads_to_locked(outbounds: &[Value], rule: &Value) -> bool {
    target(rule).is_some_and(|name| outbounds.iter().any(|o| tag(o) == name && is_locked(o)))
}

/// Leaves the direct way out of the groups that are locked, and what may lead there.
pub(crate) fn lock(config: &mut Value) -> Result<()> {
    let rest = config["route"]["final"].clone();
    let all = config["outbounds"].as_array_mut().context(tr!("模板缺少 outbounds", "The template has no outbounds"))?;
    if let Some(group) = all.iter().find(|o| is_locked(o) && o["tag"] == rest) {
        bail!(tr!(
            "「其他流量」使用策略组「{}」，不能锁定它：锁定后切换模式就不起作用了",
            "“Other traffic” uses the policy group “{}”, so it cannot be locked: the modes would have no effect",
            tag(group)
        ));
    }
    let mut open: Vec<Value> = all.iter().filter(|o| o["type"] == "direct").map(|o| o["tag"].clone()).collect();
    loop {
        let leads_there = |o: &&Value| {
            let mut members = o["outbounds"].as_array().into_iter().flatten();
            !is_locked(o) && !open.contains(&o["tag"]) && members.any(|m| open.contains(m))
        };
        let more: Vec<Value> = all.iter().filter(leads_there).map(|o| o["tag"].clone()).collect();
        if more.is_empty() {
            break;
        }
        open.extend(more);
    }
    for group in all.iter_mut().filter(|o| is_locked(o)) {
        if let Some(members) = group.get_mut("outbounds").and_then(Value::as_array_mut) {
            members.retain(|m| !open.contains(m));
        }
        if open.contains(&group["default"]) {
            group.as_object_mut().map(|g| g.shift_remove("default"));
        }
    }
    Ok(())
}

/// Takes out what only the app knows: the kernel refuses it.
pub(crate) fn strip(outbound: &mut Value) {
    if let Some(fields) = outbound.as_object_mut() {
        fields.shift_remove(PICK);
        fields.shift_remove(LOCKED);
        // The kernel changes the fastest node often. That is no reason to break a download on the one before,
        // which still works as a rule; the app closes what is left on a dead one.
        if fields.get("type").is_some_and(|t| t == "urltest") {
            fields.shift_remove("interrupt_exist_connections");
        }
    }
}

/// Whether the places of the nodes decide what any group holds.
pub fn uses_places(template: &Value) -> bool {
    list(template).iter().any(|g| g.nodes.as_ref().is_some_and(|n| !n.countries.is_empty() || !n.services.is_empty()))
}

/// Puts the nodes of the places that groups ask for in the place of these. A node whose place is not known
/// is in none.
pub fn place(template: &mut Value, places: &Places) {
    for group in template["outbounds"].as_array_mut().into_iter().flatten() {
        if let Some(nodes) = group.get_mut("nodes") {
            place_in(nodes, places);
        }
    }
}

fn place_in(selection: &mut Value, places: &Places) {
    let countries = strings(&selection["countries"]);
    let services = strings(&selection["services"]);
    let is_in = |place: &Place| {
        (countries.is_empty() || countries.contains(&place.country))
            && services.iter().all(|s| place.services.contains(s))
    };
    let asks = !countries.is_empty() || !services.is_empty();
    if let Some(selection) = selection.as_object_mut().filter(|_| asks) {
        let there: Vec<&String> = places.iter().filter(|(_, p)| is_in(p)).map(|(tag, _)| tag).collect();
        selection.shift_remove("countries");
        selection.shift_remove("services");
        selection.insert("placed".into(), json!(there));
    }
}

/// The names of the nodes a group would hold.
pub fn preview(subscriptions: &[Subscription], nodes: &Nodes, places: &Places) -> Result<Vec<String>> {
    let mut selection = selection(nodes);
    place_in(&mut selection, places);
    config::matching(subscriptions, &selection)
        .context(tr!("筛选条件不是有效的正则表达式", "The filter is not a valid regular expression"))
}

/// Follows a subscription's new name; whether anything named the old one, or led to one of its nodes.
pub fn rename_subscription(template: &mut Value, old: &str, new: &str) -> bool {
    let (before, after) = (config::tag_prefix(old), config::tag_prefix(new));
    let mut any = rename_in(template, &|name| name.strip_prefix(&before).map(|node| format!("{after}{node}")));
    for group in template["outbounds"].as_array_mut().into_iter().flatten() {
        let Some(names) = group.get_mut("nodes").and_then(|nodes| nodes.get_mut("subscriptions")) else { continue };
        for name in names.as_array_mut().into_iter().flatten().filter(|n| *n == old) {
            *name = json!(new);
            any = true;
        }
    }
    any
}

fn check_name(template: &Value, old: Option<&str>, name: &str) -> Result<()> {
    if name.is_empty() {
        bail!(tr!("请填写策略组名称", "Enter a name for the policy group"));
    }
    if [REJECT, config::EMPTY_GROUP, tailscale::TAG].contains(&name) || name.contains(NODE_MARK) {
        bail!(tr!("不能使用这个名称：{name}", "This name cannot be used: {name}"));
    }
    if old == Some(name) {
        return Ok(());
    }
    if old == Some(GLOBAL) {
        bail!(tr!(
            "「全局代理」模式使用这个策略组，不能改名",
            "The “Global” mode uses this policy group, so it cannot be renamed"
        ));
    }
    if choices(template).iter().any(|c| c == name) {
        bail!(tr!("已有同名策略组：{name}", "There already is a policy group of this name: {name}"));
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
            bail!(tr!("策略组不能互相包含：{}", "Policy groups cannot contain each other: {}", way.join(" → ")));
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
        uses.push(tr!(" {count} 条规则", "rules ({count})"));
    }
    if template["route"]["final"] == name {
        uses.push(tr!("「其他流量」", "“Other traffic”"));
    }
    let holders = list(template).into_iter().filter(|g| g.members.iter().any(|m| m == name));
    uses.extend(holders.map(|g| tr!("策略组「{}」", "policy group “{}”", g.name)));
    let ports = ports::list(template).into_iter().filter(|p| p.uses(name));
    uses.extend(ports.map(|p| tr!("端口 {} ", "port {}", p.port)));
    let devices = devices::list(template).into_iter().filter(|d| d.outbound == name);
    uses.extend(devices.map(|d| tr!("设备「{}」", "device “{}”", if d.name.is_empty() { d.key } else { d.name })));
    let networks = networks::list(template).into_iter().filter(|n| n.outbound == name);
    uses.extend(networks.map(|n| tr!("网络「{}」", "network “{}”", n.name)));
    if tailscale::relay(template) == name {
        uses.push(tr!("Tailscale 中继", "relays of Tailscale"));
    }
    if named_in(&template["dns"], name) {
        uses.push(" DNS ".into());
    }
    if named_in(&template["http_clients"], name) || named_in(&template["route"]["rule_set"], name) {
        uses.push(tr!("规则集下载", "rule set downloads"));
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
    rename_in(template, &|name| (name == old).then(|| new.to_owned()));
}

/// Gives all that leads somewhere, wherever it stands, the new name that `renamed` has for it. Whether there was any.
fn rename_in(value: &mut Value, renamed: &impl Fn(&str) -> Option<String>) -> bool {
    let mut any = false;
    match value {
        Value::Object(fields) => {
            for (key, v) in fields.iter_mut() {
                let name = v.as_str().filter(|_| REFERENCES.contains(&key.as_str())).and_then(renamed);
                match name {
                    Some(name) => (*v, any) = (json!(name), true),
                    None => any |= rename_in(v, renamed),
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|v| any |= rename_in(v, renamed)),
        _ => {}
    }
    any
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
    if !nodes.services.is_empty() {
        selection["services"] = json!(nodes.services);
    }
    selection
}

fn outbounds(template: &Value) -> &[Value] {
    template["outbounds"].as_array().map(Vec::as_slice).unwrap_or_default()
}

fn find(template: &Value, name: &str) -> Result<usize> {
    let found = outbounds(template).iter().position(|o| is_group(o) && tag(o) == name);
    found.with_context(|| tr!("没有策略组「{name}」", "No policy group “{name}”"))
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
