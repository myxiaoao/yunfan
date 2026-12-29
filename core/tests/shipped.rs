use core_lib::config::build;
use core_lib::import::bring_back;
use core_lib::rules::{self, list};
use core_lib::{groups, rule_groups, rule_sets};
use serde_json::{Value, json};

fn shipped() -> Value {
    serde_json::from_str(include_str!("../../app/ext/app-native/src/template.json")).unwrap()
}

/// What came with the app before it had more than the first rules.
fn first() -> Value {
    let mut t = shipped();
    let of_old = |v: &Value| ["cn", "geoip-cn"].iter().any(|s| v == s);
    t["route"]["rules"].as_array_mut().unwrap().retain(|r| {
        r["group"].is_null() || r.get("ip_cidr").is_some() || r.get("rule_set").is_some_and(|s| of_old(&s[0]))
    });
    t["route"]["rule_set"].as_array_mut().unwrap().retain(|s| of_old(&s["tag"]));
    t["outbounds"].as_array_mut().unwrap().truncate(3);
    t["paused_groups"] = json!([]);
    t
}

fn shown(t: &Value) -> Vec<String> {
    list(t).iter().map(|r| format!("{} {} {} {}", r.value, r.target, r.group, r.on)).collect()
}

#[test]
fn brings_a_former_user_what_a_new_one_has() {
    let mut t = first();
    let report = bring_back(&shipped(), &mut t).unwrap();
    assert_eq!(shown(&t), shown(&shipped()));
    assert_eq!((report.known, report.groups.len()), (3, 11));
    assert_eq!(report.rules + report.known, list(&t).len() - 1);
    assert_eq!(rule_groups::list(&t), rule_groups::list(&shipped()));
    build(&t, &[], &[]).unwrap();
    // Once more there is nothing left to do.
    let before = t.clone();
    let again = bring_back(&shipped(), &mut t).unwrap();
    assert_eq!((again.rules, again.groups.len(), again.sets.len()), (0, 0, 0));
    assert_eq!(shown(&t), shown(&before));
}

#[test]
fn keeps_what_is_the_users_own() {
    let mut t = shipped();
    rules::add(&mut t, "domain", "mine.example", "DIRECT", "my note", "Mine").unwrap();
    rules::add(&mut t, "domain", "also.example", "REJECT", "", "国内").unwrap();
    let key = |t: &Value, value: &str| list(t).iter().find(|r| r.value == value).unwrap().key.clone();
    let (youtube, cn, ads) = (key(&t, "youtube"), key(&t, "cn"), key(&t, "ads"));
    // Each names the rule by how it is now, so the last goes first.
    rules::set_target(&mut t, &cn, "PROXY").unwrap();
    rules::set_target(&mut t, &youtube, "DIRECT").unwrap();
    rules::set_on(&mut t, &ads, false).unwrap();
    let report = bring_back(&shipped(), &mut t).unwrap();
    let told: Vec<_> = report.rule_list.iter().map(|r| format!("{} -> {}", r.what, r.target)).collect();
    assert_eq!(
        told,
        [
            "规则集 ads（原来停用） -> REJECT",
            "规则集 youtube（原来走 DIRECT） -> YouTube",
            "规则集 cn（原来走 PROXY） -> DIRECT"
        ]
    );
    // They go first, each with what the user said of it.
    let now = list(&t);
    assert_eq!(
        (now[0].value.as_str(), now[0].note.as_str(), now[0].group.as_str()),
        ("mine.example", "my note", "Mine")
    );
    assert_eq!((now[1].value.as_str(), now[1].target.as_str()), ("also.example", "REJECT"));
    assert_eq!(shown(&t)[2..], shown(&shipped())[..]);
    build(&t, &[], &[]).unwrap();
}

#[test]
fn tells_of_groups_that_were_turned_on_or_off() {
    let mut t = shipped();
    rule_groups::set_on(&mut t, "SSH", false).unwrap();
    let paused = rule_groups::list(&t).into_iter().find(|g| !g.on && g.name != "SSH").unwrap().name;
    rule_groups::set_on(&mut t, &paused, true).unwrap();
    let report = bring_back(&shipped(), &mut t).unwrap();
    let told: Vec<_> = report.rule_list.iter().map(|r| r.what.as_str()).collect();
    assert!(told.iter().any(|w| w.ends_with("（原来停用）")), "{told:?}");
    assert!(told.iter().any(|w| w.ends_with("（会停用）")), "{told:?}");
    assert_eq!(rule_groups::list(&t), rule_groups::list(&shipped()));
}

#[test]
fn uses_what_is_there_under_other_names() {
    let geo = "https://raw.githubusercontent.com/MetaCubeX/meta-rules-dat/sing/geo/geosite";
    let mut t = json!({
        "outbounds": [
            { "type": "direct", "tag": "Direct" },
            { "type": "selector", "tag": "Main", "outbounds": ["Direct"], "nodes": {} },
            { "type": "selector", "tag": "NETFLIX", "outbounds": ["Main"] },
        ],
        "inbounds": [],
        "route": { "final": "Main", "rules": [
            { "action": "sniff" },
            { "rule_set": ["cn_domain"], "action": "route", "outbound": "Direct" },
            { "rule_set": ["ads"], "action": "route", "outbound": "Main" },
        ], "rule_set": [
            { "type": "remote", "tag": "cn_domain", "url": format!("{geo}/cn.srs"), "format": "binary" },
        ] },
    });
    // One of a name that is taken, with something else in it.
    rule_sets::add_own(&mut t, "ads", "+.a.example").unwrap();
    let report = bring_back(&shipped(), &mut t).unwrap();
    let made: Vec<_> = report.groups.iter().map(|g| g.name.as_str()).collect();
    assert!(!made.contains(&"PROXY") && !made.contains(&"自动选择") && !made.contains(&"Netflix"), "{made:?}");
    assert_eq!(report.groups[0].members, ["Main"]);
    assert_eq!(groups::list(&t).iter().filter(|g| g.name.eq_ignore_ascii_case("netflix")).count(), 1);
    let rules = list(&t);
    let way = |value: &str| rules.iter().filter(|r| r.value == value).map(|r| r.target.as_str()).collect::<Vec<_>>();
    assert_eq!((way("cn_domain"), way("ads"), way("netflix")), (vec!["Direct"], vec!["Main"], vec!["NETFLIX"]));
    assert_eq!(rules[0].value, "ads");
    let quic = t["route"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["type"] == "logical" && r["group"] == "屏蔽海外 QUIC");
    assert_eq!(quic.unwrap()["rules"][2]["rule_set"], json!(["cn_domain", "geoip-cn"]));
    assert_eq!(t["route"]["final"], "Main");
    build(&t, &[], &[]).unwrap();
}
