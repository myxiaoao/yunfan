use core_lib::config::build;
use core_lib::rule_groups::{assign, edit, leave_out_paused, list, move_to, remove, set_on};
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
    let moved = assign(&mut t, &k, "B").unwrap();
    assert_eq!(shown(&t), "Ab Bc Bd Ba e ");
    assert_eq!((&moved, assign(&mut t, &moved, "B").unwrap()), (&key(&t, "a"), key(&t, "a")));
    let k = key(&t, "e");
    assign(&mut t, &k, "A").unwrap();
    assert_eq!(shown(&t), "Ab Ae Bc Bd Ba ");
    // A new one does not cut the old one in two.
    let k = key(&t, "d");
    let moved = assign(&mut t, &k, " New ").unwrap();
    assert_eq!(shown(&t), "Ab Ae Newd Bc Ba ");
    // Under another name it is the same group.
    let moved = assign(&mut t, &moved, "Newer").unwrap();
    assert_eq!((shown(&t).as_str(), moved), ("Ab Ae Newerd Bc Ba ", key(&t, "d")));
    assert!(names(&t).iter().all(|(name, _)| name != "New"));
    assert!(assign(&mut t, "final", "A").is_err());
    let k = key(&t, "c");
    assert!(assign(&mut t, &k, " ").is_err());
}

#[test]
fn groups_move_around_the_kernels_steps() {
    let mut t = template();
    let move_to = |t: &mut Value, value: &str, to: usize| {
        let key = key(t, value);
        move_to(t, &key, to).unwrap();
    };
    move_to(&mut t, "c", 0);
    assert_eq!(shown(&t), "Bc Bd Aa Ab e ");
    assert_eq!(t["route"]["rules"][4], json!({ "action": "resolve" }));
    // Any rule of it will do.
    move_to(&mut t, "d", 1);
    assert_eq!(t, template());
    // Past more than one at once, and no further than the end.
    move_to(&mut t, "a", 9);
    assert_eq!(shown(&t), "Bc Bd e Aa Ab ");
    assert_eq!(t["route"]["rules"][4], json!({ "action": "resolve" }));
    move_to(&mut t, "a", 0);
    assert_eq!(shown(&t), "Aa Ab Bc Bd e ");
    // Of a group that stands in two places, the one that is meant.
    rules::add(&mut t, "process_name", "f", "DIRECT", "", "").unwrap();
    let k = key(&t, "f");
    rules::move_before(&mut t, &k, None).unwrap();
    t["route"]["rules"].as_array_mut().unwrap().last_mut().unwrap()["group"] = json!("A");
    assert_eq!(shown(&t), "Aa Ab Bc Bd e Af ");
    move_to(&mut t, "f", 1);
    assert_eq!(shown(&t), "Aa Ab Af Bc Bd e ");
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

#[test]
fn a_paused_group_keeps_its_rules_and_does_not_count() {
    let mut t = template();
    let counting = |t: &Value| {
        let mut t = t.clone();
        leave_out_paused(&mut t).unwrap();
        shown(&t)
    };
    set_on(&mut t, "A", false).unwrap();
    assert_eq!((shown(&t), counting(&t)), ("Aa Ab Bc Bd e ".into(), "Bc Bd e ".into()));
    assert_eq!(list(&t).iter().map(|g| g.on).collect::<Vec<_>>(), [false, true]);
    assert_eq!(build(&t, &[], &[]).unwrap().config.get("paused_groups"), None);
    edit(&mut t, "A", "C", "").unwrap();
    assert_eq!(counting(&t), "Bc Bd e ");
    // A later group of that name is another one.
    remove(&mut t, "C").unwrap();
    assert_eq!(t.get("paused_groups"), None);
    assert!(set_on(&mut t, "C", false).is_err());

    // Also when it lost its rules one by one, and another group gets its name.
    let mut other = template();
    set_on(&mut other, "A", false).unwrap();
    for name in ["a", "b"] {
        let k = key(&other, name);
        rules::remove(&mut other, &k).unwrap();
    }
    edit(&mut other, "B", "A", "").unwrap();
    assert_eq!(counting(&other), "Ac Ad e ");

    // What takes the rest counts always, so it is in no paused group.
    let last = |t: &Value| rules::list(t).pop().unwrap().group;
    let k = key(&t, "e");
    rules::remove(&mut t, &k).unwrap();
    assert_eq!(last(&t), "B");
    set_on(&mut t, "B", false).unwrap();
    assert_eq!(last(&t), "");
    // A rule for a while would be over before anyone noticed.
    rules::add_until(&mut t, "domain", "x.example", "DIRECT", "", 5).unwrap();
    set_on(&mut t, &rules::passing(), false).unwrap();
    rules::add_until(&mut t, "domain", "y.example", "DIRECT", "", 5).unwrap();
    assert!(counting(&t).contains("x.example"));
}

#[test]
fn one_rule_can_rest_alone() {
    let mut t = json!({ "outbounds": [], "route": { "rules": [
        { "domain": "a.example", "outbound": "X", "group": "G", "note": "n" },
        { "domain": "b.example", "outbound": "X", "group": "G" },
    ] } });
    let first = |t: &Value| core_lib::rules::list(t)[0].clone();
    let key = first(&t).key;
    core_lib::rules::set_on(&mut t, &key, false).unwrap();
    assert!(!first(&t).on && list(&t)[0].on);
    // It stays off with other words, or another way.
    let key = first(&t).key;
    core_lib::rules::edit(&mut t, &key, Some(("domain", "c.example")), "m").unwrap();
    let key = first(&t).key;
    core_lib::rules::set_target(&mut t, &key, "Y").unwrap();
    assert_eq!((first(&t).value.as_str(), first(&t).on), ("c.example", false));
    let mut counting = t.clone();
    leave_out_paused(&mut counting).unwrap();
    assert_eq!(core_lib::rules::list(&counting).iter().map(|r| r.value.as_str()).collect::<Vec<_>>(), ["b.example"]);
    // One added anew counts.
    core_lib::rules::add(&mut t, "domain", "c.example", "X", "", "G").unwrap();
    assert!(first(&t).on && core_lib::rules::list(&t).len() == 2);
}
