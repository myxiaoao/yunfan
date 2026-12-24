use core_lib::config::build;
use core_lib::rule_groups::{assign, edit, list, shift};
use core_lib::rules;
use serde_json::{Value, json};

/// Groups A (a, b) and B (c, d), with a step of the kernel's own inside B, then e without a group.
fn template() -> Value {
    let rule = |name: &str, group: &str| {
        let mut rule = json!({ "process_name": [name], "action": "route", "outbound": "DIRECT" });
        if !group.is_empty() {
            rule["group"] = json!(group);
        }
        rule
    };
    json!({
        "rule_groups": { "A": "about a", "B": "about b" },
        "outbounds": [{ "type": "direct", "tag": "DIRECT" }],
        "route": { "final": "DIRECT", "rules": [
            { "action": "sniff" }, rule("a", "A"), rule("b", "A"), rule("c", "B"),
            { "action": "resolve" }, rule("d", "B"), rule("e", ""),
        ] },
    })
}

fn shown(template: &Value) -> String {
    let rules = rules::list(template);
    rules.iter().filter(|r| r.key != "final").map(|r| format!("{}{} ", r.group, r.value)).collect()
}

fn key(template: &Value, value: &str) -> String {
    rules::list(template).into_iter().find(|r| r.value == value).unwrap().key
}

fn names(template: &Value) -> Vec<(String, String)> {
    list(template).into_iter().map(|g| (g.name, g.detail)).collect()
}

fn pair(name: &str, detail: &str) -> (String, String) {
    (name.into(), detail.into())
}

#[test]
fn a_rule_changes_its_group() {
    let mut t = template();
    assert_eq!(names(&t), [pair("A", "about a"), pair("B", "about b")]);
    let k = key(&t, "a");
    assign(&mut t, &k, "B").unwrap();
    assert_eq!(shown(&t), "Ab Bc Bd Ba e ");
    let k = key(&t, "e");
    assign(&mut t, &k, "A").unwrap();
    assert_eq!(shown(&t), "Ab Ae Bc Bd Ba ");
    // A new one does not cut the old one in two.
    let k = key(&t, "d");
    assign(&mut t, &k, " New ").unwrap();
    assert_eq!(shown(&t), "Ab Ae Newd Bc Ba ");
    assert!(assign(&mut t, "final", "A").is_err());
    let k = key(&t, "c");
    assert!(assign(&mut t, &k, " ").is_err());
}

#[test]
fn groups_move_around_the_kernels_steps() {
    let mut t = template();
    shift(&mut t, "B", true).unwrap();
    assert_eq!(shown(&t), "Bc Bd Aa Ab e ");
    assert_eq!(t["route"]["rules"][4], json!({ "action": "resolve" }));
    assert!(shift(&mut t, "B", true).is_err());
    shift(&mut t, "B", false).unwrap();
    assert_eq!(t, template());
    shift(&mut t, "B", false).unwrap();
    assert_eq!(shown(&t), "Aa Ab e Bc Bd ");
    assert!(shift(&mut t, "B", false).is_err());
}

#[test]
fn renames_and_forgets_groups() {
    let mut t = template();
    edit(&mut t, "A", "C", "about c").unwrap();
    assert_eq!(names(&t), [pair("C", "about c"), pair("B", "about b")]);
    assert_eq!(t["rule_groups"].as_object().unwrap().len(), 2);
    assert!(edit(&mut t, "C", "B", "").is_err());
    edit(&mut t, "C", "C", "").unwrap();
    edit(&mut t, "B", "B", " ").unwrap();
    assert_eq!(t.get("rule_groups"), None);
}

#[test]
fn the_kernel_does_not_see_them() {
    let mut t = template();
    t["route"]["rules"][1]["note"] = json!("n");
    let config = build(&t, &[], &[]).unwrap().config;
    assert_eq!(config.get("rule_groups"), None);
    let text = config.to_string();
    assert!(!text.contains("group") && !text.contains("note"), "{text}");
    assert_eq!(config["route"]["rules"].as_array().unwrap().len(), 7);
}
