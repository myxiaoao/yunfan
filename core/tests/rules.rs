use core_lib::rules::{add, add_modes, list, remove, set_target, targets};
use serde_json::{Value, json};

fn template() -> Value {
    json!({
        "outbounds": [{ "type": "direct", "tag": "DIRECT" }, { "type": "selector", "tag": "PROXY" }],
        "route": { "final": "PROXY", "rules": [
            { "action": "sniff" },
            { "ip_cidr": ["10.0.0.0/8"], "action": "route", "outbound": "DIRECT" },
            { "type": "logical", "mode": "and", "action": "reject",
              "rules": [{ "network": ["udp"] }, { "port": [443] }, { "rule_set": ["cn"], "invert": true }] },
            { "action": "resolve" },
            { "rule_set": ["cn_ip"], "action": "route", "outbound": "DIRECT" },
        ] },
    })
}

fn shown(template: &Value) -> Vec<(String, String)> {
    list(template).into_iter().map(|r| (r.condition, r.target)).collect()
}

fn pair(condition: &str, target: &str) -> (String, String) {
    (condition.into(), target.into())
}

#[test]
fn lists_only_rules_with_a_target() {
    assert_eq!(
        shown(&template()),
        [
            pair("IP 10.0.0.0/8", "DIRECT"),
            pair("协议 udp 且 端口 443 且 非（规则集 cn）", "REJECT"),
            pair("规则集 cn_ip", "DIRECT"),
            pair("其他流量", "PROXY"),
        ]
    );
    assert_eq!(targets(&template()), ["DIRECT", "PROXY", "REJECT"]);
}

#[test]
fn new_rules_win_and_replace_the_same_condition() {
    let mut t = template();
    add(&mut t, "domain_suffix", " https://www.a.example/x?y ", "DIRECT").unwrap();
    add(&mut t, "process_name", "curl", "REJECT").unwrap();
    add(&mut t, "domain_suffix", "www.a.example", "PROXY").unwrap();
    assert_eq!(t["route"]["rules"][0], json!({ "action": "sniff" }));
    let rules = shown(&t);
    assert_eq!(rules[..2], [pair("域名后缀 www.a.example", "PROXY"), pair("进程 curl", "REJECT")]);
    assert_eq!(rules.len(), 6);
    assert!(add(&mut t, "domain_suffix", "https://", "DIRECT").is_err());
    assert!(add(&mut t, "nope", "x", "DIRECT").is_err());
}

#[test]
fn changes_need_the_rules_as_they_were_listed() {
    let mut t = template();
    let listed = list(&t);
    set_target(&mut t, &listed[1].key, "PROXY").unwrap();
    assert_eq!(shown(&t)[1].1, "PROXY");
    assert_eq!(t["route"]["rules"][2]["outbound"], "PROXY");
    assert!(remove(&mut t, &listed[1].key).is_err());
    remove(&mut t, &listed[0].key).unwrap();
    assert!(remove(&mut t, &listed[2].key).is_err());
    set_target(&mut t, "final", "DIRECT").unwrap();
    assert!(set_target(&mut t, "final", "REJECT").is_err());
    assert_eq!(shown(&t).last().unwrap().1, "DIRECT");
}

#[test]
fn modes_come_before_the_rules() {
    let mut t = template();
    add_modes(&mut t).unwrap();
    let rules = t["route"]["rules"].as_array().unwrap();
    assert_eq!(rules[0], json!({ "action": "sniff" }));
    assert_eq!(rules[1], json!({ "clash_mode": "direct", "action": "route", "outbound": "DIRECT" }));
    assert_eq!(rules[2], json!({ "clash_mode": "global", "action": "route", "outbound": "PROXY" }));
    assert_eq!(rules.len(), 7);

    let mut t = template();
    t["outbounds"].as_array_mut().unwrap().push(json!({ "type": "selector", "tag": "GLOBAL" }));
    add_modes(&mut t).unwrap();
    assert_eq!(t["route"]["rules"][2]["outbound"], "GLOBAL");
}
