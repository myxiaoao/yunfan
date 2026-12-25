use core_lib::config::{add_delay_test, build, remove_tun};
use core_lib::delay::TestEntry;
use core_lib::kernel::write_config;
use core_lib::parse::parse;
use core_lib::subscription::{Store, Subscription};
use serde_json::{Value, json};

fn subscriptions(items: &[(&str, &str)]) -> Vec<Subscription> {
    let mut store = Store::default();
    for (name, links) in items {
        store.add(name, "https://example.com").unwrap().nodes = parse(links).unwrap();
    }
    store.subscriptions
}

fn template() -> Value {
    json!({ "outbounds": [
        { "type": "direct", "tag": "DIRECT" },
        { "type": "selector", "tag": "ALL", "outbounds": ["DIRECT"], "nodes": {} },
        { "type": "selector", "tag": "HK", "nodes": { "filter": "^(?=.*HK)((?!US).)*$" } },
        { "type": "selector", "tag": "B", "nodes": { "subscriptions": ["B"] } },
        { "type": "selector", "tag": "JP", "nodes": { "filter": "JP" } },
    ] })
}

fn group<'a>(config: &'a Value, tag: &str) -> &'a Value {
    &config["outbounds"].as_array().unwrap().iter().find(|o| o["tag"] == tag).unwrap()["outbounds"]
}

const A: &str = "trojan://p@a.example:443#HK\ntrojan://p@b.example:443#HK\ntrojan://p@c.example:443#HK-US";

#[test]
fn merges_enabled_subscriptions() {
    let mut subs = subscriptions(&[("A", A), ("B", "trojan://p@d.example:443#HK"), ("C", A)]);
    subs[2].enabled = false;
    let built = build(&template(), &subs, &[]).unwrap();
    assert_eq!(built.nodes, ["A / HK", "A / HK #2", "A / HK-US", "B / HK"]);
    assert_eq!(group(&built.config, "ALL"), &json!(["DIRECT", "A / HK", "A / HK #2", "A / HK-US", "B / HK"]));
    assert_eq!(group(&built.config, "HK"), &json!(["A / HK", "A / HK #2", "B / HK"]));
    assert_eq!(group(&built.config, "B"), &json!(["B / HK"]));
    assert_eq!(group(&built.config, "JP"), &json!(["NO-NODE"]));
}

#[test]
fn goes_directly_until_there_is_a_node() {
    let template = json!({ "outbounds": [
        { "type": "direct", "tag": "DIRECT" },
        { "type": "selector", "tag": "PROXY", "outbounds": ["AUTO", "BOTH", "DIRECT"], "nodes": {}, "default": "AUTO" },
        { "type": "urltest", "tag": "AUTO", "outbounds": [], "nodes": {}, "interrupt_exist_connections": true },
        { "type": "selector", "tag": "HK", "nodes": { "filter": "HK" } },
        { "type": "selector", "tag": "BOTH", "outbounds": ["AUTO", "HK"] },
    ] });
    let config = build(&template, &[], &[]).unwrap().config;
    // Also a group that only holds others without a node.
    assert_eq!(group(&config, "PROXY"), &json!(["DIRECT"]));
    assert!(config["outbounds"].as_array().unwrap().iter().all(|o| o.get("default").is_none()));
    assert_eq!(group(&config, "BOTH"), &json!(["AUTO", "HK"]));
    // What holds only nodes still lets nothing out.
    assert_eq!((group(&config, "AUTO"), group(&config, "HK")), (&json!(["NO-NODE"]), &json!(["NO-NODE"])));
    // One node anywhere is enough for the user's own order, also where a group stays empty.
    let config = build(&template, &subscriptions(&[("A", "trojan://p@a.example:443#JP")]), &[]).unwrap().config;
    assert_eq!(group(&config, "PROXY"), &json!(["AUTO", "BOTH", "DIRECT", "A / JP"]));
    assert_eq!((group(&config, "AUTO"), group(&config, "HK")), (&json!(["A / JP"]), &json!(["NO-NODE"])));
    assert!(!config.to_string().contains("interrupt_exist_connections"));
}

#[test]
fn without_tun_no_fake_addresses() {
    let mut config = json!({
        "inbounds": [{ "type": "mixed" }, { "type": "tun" }],
        "dns": {
            "servers": [{ "type": "https", "tag": "cn" }, { "type": "fakeip", "tag": "fake" }],
            "rules": [{ "domain_suffix": ["lan"], "server": "cn" }, { "query_type": ["A"], "server": "fake" }, { "action": "predefined" }],
        },
    });
    remove_tun(&mut config);
    assert_eq!(config["inbounds"], json!([{ "type": "mixed" }]));
    assert_eq!(config["dns"]["rules"].as_array().unwrap().len(), 2);
}

#[test]
fn delay_tests_reach_each_node_first() {
    let mut template = template();
    template["route"] = json!({ "rules": [{ "action": "sniff" }] });
    let mut built = build(&template, &subscriptions(&[("A", A)]), &[]).unwrap();
    add_delay_test(&mut built, &TestEntry { port: 19000, password: "p".into() });
    let rules = built.config["route"]["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 5);
    assert_eq!(rules[1]["auth_user"], json!(["node-1"]));
    assert_eq!(rules[1]["outbound"], json!(built.nodes[1]));
    // The way around the nodes tells whether the network itself is down.
    assert_eq!(rules[3]["auth_user"], json!(["node-3"]));
    assert_eq!(rules[3]["outbound"], "DIRECT");
    assert_eq!(rules[4], json!({ "action": "sniff" }));
    assert_eq!(built.config["inbounds"][0]["listen"], "127.0.0.1");
    assert_eq!(built.config["inbounds"][0]["users"].as_array().unwrap().len(), 4);

    // Downloads go as the kernel's own would, or as all else does.
    let mut way = |route: Value| {
        template["route"] = route;
        template["http_clients"] = json!([{ "tag": "rules", "detour": "HK" }]);
        let mut built = build(&template, &subscriptions(&[("A", A)]), &[]).unwrap();
        add_delay_test(&mut built, &TestEntry { port: 19000, password: "p".into() });
        built.config["route"]["rules"][4].clone()
    };
    assert_eq!(way(json!({ "final": "ALL", "default_http_client": "rules" }))["outbound"], "HK");
    assert_eq!(
        way(json!({ "final": "ALL" })),
        json!({ "inbound": ["delay-test"], "auth_user": ["download"], "action": "route", "outbound": "ALL" })
    );
    // Who sends only some of the traffic through nodes still needs one for what is blocked.
    assert_eq!(way(json!({ "final": "DIRECT" }))["outbound"], "ALL");
}

/// Needs the kernel: `SING_BOX=/path/to/sing-box cargo test -- --ignored`.
#[test]
#[ignore]
fn invalid_node_does_not_break_the_rest() {
    let binary = std::env::var("SING_BOX").expect("SING_BOX");
    let bad = "ss://bad-cipher:p@a.example:1#bad\nvless://u@a.example:1?security=reality&pbk=zz#key";
    let subs = subscriptions(&[("Bad", bad), ("A", A)]);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    let entry = TestEntry { port: 19000, password: "p".into() };
    let (built, skipped) = write_config(binary.as_ref(), &template(), &subs, Some(&entry), &path).unwrap();
    assert_eq!(built.nodes.len(), 3);
    assert_eq!(skipped.iter().map(|s| s.tag.as_str()).collect::<Vec<_>>(), ["Bad / bad", "Bad / key"]);
    assert!(path.exists());

    let mut broken = template();
    broken["nope"] = json!(1);
    assert!(write_config(binary.as_ref(), &broken, &subs, None, &path).is_err());
    assert!(path.exists());
}
