use core_lib::destination::Destination;
use core_lib::rules::{self, add, add_modes, edit, explain, list, move_before, put_back, remove, set_target, targets};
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
    list(template).into_iter().map(|r| (format!("{} {}", r.label, r.value).trim().to_owned(), r.target)).collect()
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
            pair("组合 协议 UDP 且 端口 443 且 非（规则集 cn）", "REJECT"),
            pair("规则集 cn_ip", "DIRECT"),
            pair("其他流量", "PROXY"),
        ]
    );
    assert_eq!(targets(&template()), ["DIRECT", "PROXY", "REJECT"]);
}

#[test]
fn new_rules_win_and_replace_the_same_condition() {
    let mut t = template();
    add(&mut t, "domain_suffix", " https://www.a.example/x?y ", "DIRECT", "", "").unwrap();
    add(&mut t, "process_name", "curl", "REJECT", "", "").unwrap();
    add(&mut t, "domain_suffix", "www.a.example", "PROXY", "", "").unwrap();
    assert_eq!(t["route"]["rules"][0], json!({ "action": "sniff" }));
    let rules = shown(&t);
    assert_eq!(rules[..2], [pair("域名 www.a.example", "PROXY"), pair("软件 curl", "REJECT")]);
    assert_eq!(rules.len(), 6);
    assert!(add(&mut t, "domain_suffix", "https://", "DIRECT", "", "").is_err());
    assert!(add(&mut t, "nope", "x", "DIRECT", "", "").is_err());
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
fn edits_a_rule_in_its_place() {
    let mut t = template();
    let listed = list(&t);
    assert_eq!(listed[0].simple, Some(("ip_cidr".into(), "10.0.0.0/8".into())));
    // Several conditions, and the last rule, are more than one kind and value.
    let is_simple: Vec<bool> = listed.iter().map(|r| r.simple.is_some()).collect();
    assert_eq!(is_simple, [true, false, true, false]);
    edit(&mut t, &listed[0].key, Some(("domain_suffix", "https://a.example/")), "").unwrap();
    assert_eq!(
        t["route"]["rules"][1],
        json!({ "domain_suffix": ["a.example"], "action": "route", "outbound": "DIRECT" })
    );
    assert!(edit(&mut t, &listed[1].key, Some(("ip_cidr", "1.1.1.1")), "").is_err());
    add(&mut t, "process_name", "curl", "REJECT", "", "").unwrap();
    let key = list(&t)[0].key.clone();
    assert!(edit(&mut t, &key, Some(("domain_suffix", "a.example")), "").is_err());
    // It can be changed on by the key that gives.
    let key = edit(&mut t, &key, Some(("process_name", "curl")), "mine").unwrap();
    assert_eq!(key, list(&t)[0].key);
    edit(&mut t, &key, Some(("process_name", "wget")), "").unwrap();
    assert_eq!(shown(&t)[0], pair("软件 wget", "REJECT"));
}

#[test]
fn moves_rules_among_those_listed() {
    let order = |t: &Value| -> Vec<String> { list(t).into_iter().map(|r| r.label + &r.value).collect() };
    let mut t = template();
    let start = order(&t);
    let keys: Vec<String> = list(&t).into_iter().map(|r| r.key).collect();
    move_before(&mut t, &keys[2], Some(&keys[0])).unwrap();
    assert_eq!(order(&t)[..3], [start[2].clone(), start[0].clone(), start[1].clone()]);
    // The kernel's own steps stay where they are.
    assert_eq!(t["route"]["rules"][0], json!({ "action": "sniff" }));

    let mut t = template();
    move_before(&mut t, &keys[0], None).unwrap();
    assert_eq!(order(&t)[..3], [start[1].clone(), start[2].clone(), start[0].clone()]);
    assert_eq!(list(&t).last().unwrap().key, "final");
    assert!(move_before(&mut t, &keys[0], None).is_err());

    let mut t = template();
    move_before(&mut t, &keys[0], Some(&keys[2])).unwrap();
    assert_eq!(order(&t)[..3], [start[1].clone(), start[0].clone(), start[2].clone()]);
}

#[test]
fn a_removed_rule_goes_back_to_its_place() {
    let mut t = template();
    let key = list(&t)[1].key.clone();
    let removed = remove(&mut t, &key).unwrap();
    assert_eq!(list(&t).len(), 3);
    put_back(&mut t, &removed).unwrap();
    assert_eq!(t, template());
    assert!(put_back(&mut t, "final").is_err());
}

#[test]
fn a_removed_rule_goes_back_to_its_group() {
    let rule =
        |name: &str, group: &str| json!({ "domain": [name], "action": "route", "outbound": "DIRECT", "group": group });
    let of = |rules: &[Value]| json!({ "outbounds": [], "route": { "rules": rules } });
    let shown =
        |t: &Value| list(t).into_iter().map(|r| r.value).filter(|v| !v.is_empty()).collect::<Vec<_>>().join(" ");
    // Those beside it are others by now.
    let removed = json!([2, rule("b1", "B"), rule("gone", "A"), null]).to_string();
    let back = |rules: &[Value]| {
        let mut t = of(rules);
        put_back(&mut t, &removed).unwrap();
        shown(&t)
    };
    let (a1, a2, b2) = (rule("a1", "A"), rule("a2", "A"), rule("b2", "B"));
    assert_eq!(back(&[a1.clone(), a2.clone(), b2.clone()]), "a1 a2 b1 b2");
    // One more came before it meanwhile, and its place is in the middle of the other group.
    let new = rule("n", "N");
    assert_eq!(back(&[new.clone(), a1.clone(), a2.clone(), b2]), "n a1 a2 b1 b2");
    // It was the only one of its group.
    assert_eq!(back(&[a1.clone(), a2.clone()]), "a1 a2 b1");
    // A group that stood in two parts around it does again, also when another rule came before all.
    let mut t = of(&[a1, rule("b1", "B"), a2]);
    let key = list(&t)[1].key.clone();
    let removed = remove(&mut t, &key).unwrap();
    let mut later = t.clone();
    put_back(&mut t, &removed).unwrap();
    assert_eq!(shown(&t), "a1 b1 a2");
    later["route"]["rules"].as_array_mut().unwrap().insert(0, rule("n", "N"));
    put_back(&mut later, &removed).unwrap();
    assert_eq!(shown(&later), "n a1 b1 a2");
}

#[test]
fn has_words_for_the_rules_of_the_app() {
    let tun = json!({ "inbound": ["tun"], "ip_version": 6 });
    let ipv6 = json!({ "type": "logical", "mode": "and", "action": "reject", "rules": [tun, { "port": [53], "invert": true }] });
    let lan = json!({ "type": "logical", "mode": "and", "action": "reject", "rules": [{ "inbound": ["lan-192.0.2.5", "tun"] }] });
    assert_eq!(rules::describe(&ipv6), "拦截 IPv6");
    assert_eq!(rules::describe(&lan), "局域网设备访问这台电脑");
    assert_eq!(
        rules::describe(&json!({ "source_ip_cidr": ["192.0.2.1/32"], "action": "reject" })),
        "来源 IP 192.0.2.1"
    );
}

#[test]
fn explains_a_connections_rule() {
    assert_eq!(explain("final"), "其他流量");
    assert_eq!(explain("rule_set=geolocation-!cn => route(PROXY)"), "规则集 geolocation-!cn");
    assert_eq!(explain("domain_suffix=a.example => route(DIRECT)"), "域名 a.example");
    assert_eq!(explain("network=udp port=443 => reject"), "network=udp port=443");
    assert_eq!(explain("new_field=x => route(A)"), "new_field=x");
}

#[test]
fn notes_and_groups_stay_with_their_rules() {
    let mut t = template();
    add(&mut t, "ip_cidr", "1.2.3.4/32", "DIRECT", " my server ", "Mine").unwrap();
    add(&mut t, "process_name", "curl", "PROXY", "", "Mine").unwrap();
    let rules = list(&t);
    assert_eq!((rules[0].value.as_str(), rules[0].group.as_str()), ("curl", "Mine"));
    assert_eq!((rules[1].value.as_str(), rules[1].note.as_str()), ("1.2.3.4", "my server"));
    assert_eq!(rules[1].simple, Some(("ip_cidr".into(), "1.2.3.4/32".into())));

    edit(&mut t, &rules[1].key, Some(("ip_cidr", "1.2.3.5")), "moved").unwrap();
    let edited = list(&t)[1].clone();
    assert_eq!((edited.value.as_str(), edited.note.as_str(), edited.group.as_str()), ("1.2.3.5", "moved", "Mine"));
    // A rule with more to it can still have a note.
    let key = list(&t)[3].key.clone();
    edit(&mut t, &key, None, "QUIC").unwrap();
    assert_eq!(list(&t)[3].note, "QUIC");
    set_target(&mut t, &edited.key, "REJECT").unwrap();
    assert_eq!(list(&t)[1].note, "moved");
    // Sending the same elsewhere keeps what was said about it, and goes before all.
    add(&mut t, "ip_cidr", "1.2.3.5", "PROXY", "", "").unwrap();
    let first = &list(&t)[0];
    assert_eq!((first.note.as_str(), first.group.as_str(), first.target.as_str()), ("moved", "", "PROXY"));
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

#[test]
fn adds_rules_of_each_kind() {
    let mut t = json!({ "route": { "rules": [], "rule_set": [{ "tag": "cn" }] } });
    let put = |t: &mut Value, kind: &str, value: &str| add(t, kind, value, "DIRECT", "", "");
    let mut last = |kind: &str, value: &str| {
        put(&mut t, kind, value).unwrap();
        let rule = list(&t).remove(0);
        (rule.label, rule.value, rule.simple.unwrap().1)
    };
    let told = |label: &str, value: &str, own: &str| (label.to_owned(), value.to_owned(), own.to_owned());
    assert_eq!(last("domain", "https://www.a.example/x"), told("完整域名", "www.a.example", "www.a.example"));
    assert_eq!(last("domain_keyword", "ads"), told("域名包含", "ads", "ads"));
    assert_eq!(last("rule_set", "cn"), told("规则集", "cn", "cn"));
    assert_eq!(last("process_name", "curl"), told("软件", "curl", "curl"));
    // A whole app, whose helpers have other names.
    assert_eq!(last("process_name", "A (b)-c.app"), told("软件", "A (b)-c.app", "A (b)-c.app"));
    assert_eq!(last("port", " 443 "), told("端口", "443", "443"));
    assert_eq!(last("port", "8000-9000"), told("端口", "8000–9000", "8000-9000"));
    let at = |path: &str| Destination { process_path: path.into(), ..Destination::default() };
    let app = json!({ "process_path_regex": t["route"]["rules"][2]["process_path_regex"] });
    assert!(at("/Applications/A (b)-c.app/Contents/Frameworks/Helper.app/Contents/MacOS/Helper").meets(&app));
    assert!(!at("/Applications/My A (b)-c.app/Contents/MacOS/A").meets(&app));
    assert_eq!(rules::explain("process_path_regex=/WeChat\\.app/ => route(DIRECT)"), "软件 WeChat.app");
    assert_eq!(rules::explain("process_path_regex=^/opt/ => route(DIRECT)"), "软件正则 ^/opt/");
    assert_eq!(t["route"]["rules"][0]["port_range"], json!(["8000:9000"]));
    assert_eq!(t["route"]["rules"][1]["port"], json!([443]));
    for bad in ["http", "0", "70000", "9-8", "1-"] {
        assert!(put(&mut t, "port", bad).is_err(), "{bad}");
    }
    assert!(put(&mut t, "rule_set", "none").is_err());
    let key = list(&t).remove(0).key;
    edit(&mut t, &key, Some(("port", "22")), "").unwrap();
    assert_eq!(t["route"]["rules"][0], json!({ "port": [22], "action": "route", "outbound": "DIRECT" }));
}

#[test]
fn adds_many_in_their_order_or_none() {
    let mut t = json!({ "outbounds": [], "route": { "rules": [], "final": "PROXY" } });
    let values = ["a.example", "b.example"].map(String::from);
    rules::add_many(&mut t, ("domain_suffix", &values), "DIRECT", "n", "G", None).unwrap();
    let shown = |t: &Value| list(t).into_iter().map(|r| r.value).collect::<Vec<_>>();
    assert_eq!(shown(&t), ["a.example", "b.example", ""]);
    assert!(rules::add_many(&mut t, ("port", &["80".into(), "x".into()]), "DIRECT", "", "", None).is_err());
}

#[test]
fn some_rules_end() {
    let mut t = json!({ "outbounds": [], "route": { "rules": [
        { "action": "sniff" },
        { "domain_suffix": ["a.example"], "action": "route", "outbound": "DIRECT", "note": "own" },
    ], "final": "PROXY" } });
    let before = t.clone();
    let shown = |t: &Value| list(t).into_iter().map(|r| (r.target, r.until)).collect::<Vec<_>>();
    rules::add_until(&mut t, "domain_suffix", "a.example", "REJECT", "", 100).unwrap();
    rules::add_until(&mut t, "domain_suffix", "b.example", "REJECT", "", 200).unwrap();
    // The one it stands in for stays, and a second takes the place of the first.
    rules::add_until(&mut t, "domain_suffix", "a.example", "PROXY", "", 150).unwrap();
    let proxy = |until| ("PROXY".to_owned(), until);
    assert_eq!(shown(&t), [proxy(Some(150)), ("REJECT".into(), Some(200)), ("DIRECT".into(), None), proxy(None)]);
    assert_eq!((list(&t)[0].group.as_str(), rules::next_end(&t)), (rules::passing().as_str(), Some(150)));
    // The kernel hears nothing of it.
    let config = core_lib::config::build(&t, &[], &[]).unwrap().config;
    assert!(!config.to_string().contains("until"));

    let mut kept = t.clone();
    let key = list(&kept)[1].key.clone();
    rules::keep(&mut kept, &key).unwrap();
    let of_b = list(&kept).into_iter().find(|r| r.value == "b.example").unwrap();
    assert_eq!((of_b.until, of_b.group.as_str()), (None, ""));

    assert!(rules::expire(&mut t, 149).unwrap().is_empty());
    assert_eq!(rules::expire(&mut t, 200).unwrap(), ["域名 a.example", "域名 b.example"]);
    assert_eq!((t, rules::next_end(&before)), (before.clone(), None));
    // One for good takes the place of both.
    let mut t = before;
    rules::add_until(&mut t, "domain_suffix", "a.example", "REJECT", "", 100).unwrap();
    add(&mut t, "domain_suffix", "a.example", "PROXY", "", "").unwrap();
    assert_eq!(shown(&t), [proxy(None), proxy(None)]);
    assert_eq!(list(&t)[0].note, "own");
}

#[test]
fn writes_domains_as_the_kernel_compares_them() {
    let mut t = template();
    add(&mut t, "domain_keyword", "OpenAI", "DIRECT", "", "").unwrap();
    add(&mut t, "domain_suffix", "https://Bank.Example.com/x", "DIRECT", "", "").unwrap();
    add(&mut t, "domain_suffix", "+.b.example", "DIRECT", "", "").unwrap();
    let values: Vec<String> = list(&t).into_iter().map(|r| r.value).take(3).collect();
    assert_eq!(values, ["b.example", "bank.example.com", "openai"]);
    // Those from before, wherever they are. Names of programs keep their letters.
    let mut old = json!({
        "route": { "rules": [{ "rules": [{ "domain": "A.Example" }, { "process_name": ["Safari"] }] }],
                   "rule_set": [{ "tag": "Mine", "rules": [{ "domain_suffix": ["B.Example"] }] }] },
        "dns": { "rules": [{ "domain_keyword": ["ADS"], "server": "CN" }] },
    });
    rules::lower_domains(&mut old);
    assert_eq!(old["route"]["rules"][0]["rules"], json!([{ "domain": "a.example" }, { "process_name": ["Safari"] }]));
    assert_eq!(old["route"]["rule_set"][0], json!({ "tag": "Mine", "rules": [{ "domain_suffix": ["b.example"] }] }));
    assert_eq!(old["dns"]["rules"][0], json!({ "domain_keyword": ["ads"], "server": "CN" }));
}
