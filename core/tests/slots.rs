use core_lib::destination::Destination;
use core_lib::rule_sets::edit;
use core_lib::rules::{add, add_modes, list, move_before, remove, set_target};
use core_lib::slots::{Slots, arrange};
use serde_json::{Value, json};
use std::path::Path;

fn template() -> Value {
    json!({
        "outbounds": [
            { "type": "direct", "tag": "DIRECT" },
            { "type": "selector", "tag": "PROXY" },
            { "type": "selector", "tag": "GLOBAL" },
        ],
        "route": { "final": "PROXY", "rule_set": [{ "type": "inline", "tag": "cn", "rules": [] }], "rules": [
            { "action": "sniff" },
            { "domain_suffix": ["a.example"], "action": "route", "outbound": "DIRECT", "note": "n", "group": "g" },
            { "port": [22], "action": "route", "outbound": "DIRECT" },
            { "type": "logical", "mode": "and", "action": "reject", "rules": [{ "network": ["udp"] }, { "port": [443] }] },
            { "domain": ["b.example"], "action": "route", "outbound": "PROXY" },
            { "action": "resolve" },
            { "rule_set": ["cn"], "action": "route", "outbound": "DIRECT" },
            { "ip_cidr": ["10.0.0.0/8"], "action": "route", "outbound": "DIRECT" },
        ] },
    })
}

/// The config of a template, by way of slots, and what they hold.
fn config(template: &Value, dir: &Path, running: Option<&Slots>) -> (Value, Slots) {
    let mut config = template.clone();
    add_modes(&mut config).unwrap();
    let slots = arrange(&mut config, dir, running).unwrap();
    slots.publish(dir).unwrap();
    (config, slots)
}

/// Each condition with where it leads, in the order the kernel meets them.
fn order(config: &Value, dir: &Path) -> Vec<(Value, Value)> {
    let mut order = vec![];
    for rule in config["route"]["rules"].as_array().unwrap() {
        let way = json!([rule["action"], rule["outbound"]]);
        let mut condition = rule.clone();
        ["action", "outbound", "note", "group"]
            .iter()
            .for_each(|k| drop(condition.as_object_mut().unwrap().remove(*k)));
        match condition["rule_set"][0].as_str().filter(|n| n.starts_with("own-")) {
            Some(name) => {
                let file = std::fs::read(dir.join(format!("rules/{name}.json"))).unwrap();
                let file: Value = serde_json::from_slice(&file).unwrap();
                order.extend(file["rules"].as_array().unwrap().iter().map(|r| (r.clone(), way.clone())));
            }
            None => order.push((condition, way)),
        }
    }
    order
}

/// The order the template asks for.
fn wanted(template: &Value, dir: &Path) -> Vec<(Value, Value)> {
    let mut plain = template.clone();
    add_modes(&mut plain).unwrap();
    order(&plain, dir)
}

#[test]
fn changes_that_fit_leave_the_config_alone() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let mut t = template();
    let (running, slots) = config(&t, dir, None);
    assert_eq!(order(&running, dir), wanted(&t, dir));

    let same = |t: &Value| {
        let (next, _) = config(t, dir, Some(&slots));
        assert_eq!(order(&next, dir), wanted(t, dir));
        next == running
    };
    assert!(same(&t));
    // New rules before all others, leading to different places, and one more for a place in use.
    add(&mut t, "domain", "c.example", "PROXY", "", "").unwrap();
    add(&mut t, "process_name", "curl", "REJECT", "", "").unwrap();
    add(&mut t, "domain_suffix", "d.example", "DIRECT", "", "g").unwrap();
    assert!(same(&t));
    // Another place for a new rule, and rules that go or change places among their like.
    let key = list(&t)[0].key.clone();
    set_target(&mut t, &key, "DIRECT").unwrap();
    assert!(same(&t));
    let keys: Vec<String> = list(&t).into_iter().map(|r| r.key).collect();
    remove(&mut t, &keys[4]).unwrap();
    move_before(&mut t, &keys[3], Some(&keys[2])).unwrap();
    assert!(same(&t));
    // A step of the kernel's, and what is no plain rule, need another config.
    let own = list(&t).into_iter().find(|r| r.simple.is_none()).unwrap();
    remove(&mut t, &own.key).unwrap();
    assert!(!same(&t));
}

#[test]
fn a_set_the_user_writes_has_a_file_of_its_own() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let mut t = template();
    let (before, slots) = config(&t, dir, None);
    let set = before["route"]["rule_set"][0].clone();
    assert_eq!((&set["type"], &set["tag"], &set["format"]), (&json!("local"), &json!("cn"), &json!("source")));

    edit(&mut t, "cn", "# mine\na.example").unwrap();
    let (after, _) = config(&t, dir, Some(&slots));
    assert_eq!(after, before);
    let file: Value = serde_json::from_slice(&std::fs::read(set["path"].as_str().unwrap()).unwrap()).unwrap();
    assert_eq!(file["rules"], json!([{ "domain": ["a.example"] }]));

    // Only one that DNS rules name needs another config for its first address, and none for the next.
    edit(&mut t, "cn", "10.0.0.0/8").unwrap();
    assert_eq!(config(&t, dir, Some(&slots)).0, before);
    t["dns"] = json!({ "rules": [{ "rule_set": "cn", "server": "x" }] });
    let (with_address, slots) = config(&t, dir, Some(&slots));
    assert_ne!(with_address["route"], before["route"]);
    edit(&mut t, "cn", "10.0.0.0/8\n192.168.0.0/16").unwrap();
    assert_eq!(config(&t, dir, Some(&slots)).0, with_address);
}

#[test]
fn a_set_may_have_a_name_like_a_slot() {
    let dir = tempfile::tempdir().unwrap();
    let mut t = template();
    core_lib::rule_sets::add_own(&mut t, "own-list", "c.example").unwrap();
    add(&mut t, "rule_set", "own-list", "PROXY", "", "").unwrap();
    let (running, slots) = config(&t, dir.path(), None);
    assert_eq!(config(&t, dir.path(), Some(&slots)).0, running);
    let rule = json!({ "rule_set": ["own-list"], "action": "route", "outbound": "PROXY" });
    assert_eq!(slots.behind(&rule, &Destination::default()), Some(&rule));
}

#[test]
fn the_order_holds_through_any_changes() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let mut t = template();
    let (mut running, mut slots) = config(&t, dir, None);
    let (mut seed, mut kept) = (7u32, 0);
    let mut random = |below: usize| {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
        (seed >> 16) as usize % below
    };
    for i in 0..300 {
        let keys: Vec<String> = list(&t).into_iter().map(|r| r.key).filter(|k| k != "final").collect();
        let target = ["DIRECT", "PROXY", "REJECT"][random(3)];
        match random(6) {
            0 | 1 => add(&mut t, "domain", &format!("{i}.example"), target, "", "").unwrap(),
            2 if keys.len() > 6 => drop(remove(&mut t, &keys[random(keys.len())]).unwrap()),
            3 => set_target(&mut t, &keys[random(keys.len())], target).unwrap(),
            _ => {
                let before = Some(random(keys.len() + 1)).and_then(|i| keys.get(i)).map(String::as_str);
                let _ = move_before(&mut t, &keys[random(keys.len())], before);
            }
        }
        let (next, next_slots) = config(&t, dir, Some(&slots));
        assert_eq!(order(&next, dir), wanted(&t, dir), "after {i} changes");
        kept += usize::from(next == running);
        (running, slots) = (next, next_slots);
    }
    // Even at random, many changes need no other config.
    assert!(kept > 60, "{kept}");
}

#[test]
fn tells_the_rule_in_a_slot() {
    let dir = tempfile::tempdir().unwrap();
    let (config, slots) = config(&template(), dir.path(), None);
    let rules = config["route"]["rules"].as_array().unwrap();
    let first = rules.iter().find(|r| {
        let name = r["rule_set"][0].as_str().unwrap_or_default();
        name.starts_with("own-")
            && std::fs::read_to_string(dir.path().join(format!("rules/{name}.json"))).unwrap().contains("a.example")
    });
    let slot = first.unwrap();
    let behind = |pair: &str| slots.behind(slot, &Destination::from_pair(pair));
    assert_eq!(behind("x.a.example:443"), Some(&json!({ "domain_suffix": ["a.example"] })));
    assert_eq!(behind("1.2.3.4:22"), Some(&json!({ "port": [22] })));
    assert_eq!(behind("1.2.3.4:80"), None);
    let words = format!("rule_set={} => route(DIRECT)", slot["rule_set"][0].as_str().unwrap());
    let to = Destination::from_pair("a.example:1");
    assert_eq!(slots.explain(&words, &to), Some(Some(&json!({ "domain_suffix": ["a.example"] }))));
    assert_eq!(slots.explain("rule_set=cn => route(DIRECT)", &to), None);
    assert_eq!(slots.behind(&rules[0], &to), Some(&rules[0]));
}
