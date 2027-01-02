use core_lib::config::{add_delay_test, ask_router, block_ipv6, build, is_added, remove_tun};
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
fn refuses_ipv6_before_anything_else() {
    let mut t = template();
    t["inbounds"] =
        json!([{ "type": "mixed", "tag": "mixed" }, { "type": "tun", "tag": "tun", "address": ["198.18.0.1/30"] }]);
    t["route"] = json!({ "rules": [{ "action": "sniff" }] });
    let without = build(&t, &[], &[]).unwrap().config;
    assert_eq!(without["route"]["rules"].as_array().unwrap().len(), 1);

    let mut own = t.clone();
    own["inbounds"][1]["address"] = json!(["198.18.0.1/30", "fd00::1/126"]);
    let before = own.clone();
    block_ipv6(&mut own);
    assert_eq!(own, before);

    block_ipv6(&mut t);
    let config = build(&t, &[], &[]).unwrap().config;
    let rules = config["route"]["rules"].as_array().unwrap();
    assert_eq!((&rules[0]["outbound"], &rules[1]["action"], rules.len()), (&json!("DIRECT"), &json!("reject"), 3));
    assert_eq!(rules[1]["rules"][0], json!({ "inbound": ["tun"], "ip_version": 6 }));
    assert!(is_added(&rules[0]) && is_added(&rules[1]) && !is_added(&rules[2]));
}

#[test]
fn asks_the_router_for_its_own_names() {
    let mut t =
        json!({ "dns": { "servers": [{ "tag": "cn" }], "rules": [{ "domain_suffix": ["lan"], "server": "cn" }] } });
    ask_router(&mut t, "192.168.1.1".parse().unwrap());
    // The first server is the one for all the rest.
    assert_eq!((&t["dns"]["servers"][0]["tag"], &t["dns"]["servers"][1]["type"]), (&json!("cn"), &json!("udp")));
    assert_eq!(t["dns"]["rules"][0]["server"], t["dns"]["servers"][1]["tag"]);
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

#[test]
fn keeps_the_connections_to_nodes_alive() {
    let text = "proxies:\n  - {name: in, type: trojan, server: a.example, port: 443, password: p}\n  \
                - {name: out, type: trojan, server: b.example, port: 443, password: p, dialer-proxy: in}\n  \
                - {name: st, type: ss, server: c.example, port: 443, cipher: aes-128-gcm, password: p, \
                plugin: shadow-tls, plugin-opts: {host: h.example, password: x, version: 3}}\n";
    let mut store = Store::default();
    store.add("A", "https://a.example").unwrap().nodes = parse(text).unwrap();
    let template = json!({ "outbounds": [{ "type": "direct", "tag": "D" }] });
    let config = build(&template, &store.subscriptions, &[]).unwrap().config;
    let every = |tag: &str| {
        let all = config["outbounds"].as_array().unwrap();
        all.iter().find(|o| o["tag"] == tag).unwrap()["tcp_keep_alive"].as_str().map(str::to_owned)
    };
    // Only what makes a connection to a server does so, and that is not one that goes through another.
    let is_kept = ["A / in", "shadow-tls: A / st", "A / out", "A / st", "D"].map(|tag| every(tag).is_some());
    assert_eq!(is_kept, [true, true, false, false, false]);
}

#[test]
fn reaches_a_node_through_its_shadow_tls() {
    let node = "proxies:\n  - {name: s, type: ss, server: a.example, port: 443, cipher: aes-128-gcm, password: p, \
        plugin: shadow-tls, plugin-opts: {host: b.example, password: x, version: 3}, dialer-proxy: in}\n\
        \x20 - {name: in, type: trojan, server: c.example, port: 443, password: p}";
    let config = build(&template(), &subscriptions(&[("A", node)]), &[]).unwrap();
    assert_eq!(config.nodes, ["A / s", "A / in"]);
    let all = config.config["outbounds"].as_array().unwrap();
    let hull = all.iter().find(|o| o["type"] == "shadowtls").unwrap();
    assert_eq!((&all[0]["detour"], all[0].get("shadow_tls")), (&hull["tag"], None));
    assert_eq!((&hull["server"], &hull["detour"]), (&json!("a.example"), &json!("A / in")));
    assert_eq!(hull["tls"]["server_name"], "b.example");
    // It is no choice of its own.
    assert_eq!(group(&config.config, "ALL"), &json!(["DIRECT", "A / s", "A / in"]));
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
    // What a node goes through is not in the list, and still it is the node that is left out.
    let shadow = |version: u8| {
        let hiding = format!("{{mode: shadow-tls, host: b.example, password: p, version: {version}}}");
        format!(
            "proxies: [{{name: s{version}, type: snell, server: a.example, port: 1, psk: p, version: 4, obfs-opts: {hiding}}}]"
        )
    };
    let both = subscriptions(&[("Good", &shadow(3)), ("Bad", &shadow(9))]);
    let (some, left_out) = write_config(binary.as_ref(), &template(), &both, None, &path).unwrap();
    assert_eq!((some.nodes, left_out[0].tag.as_str(), left_out.len()), (vec!["Good / s3".into()], "Bad / s9", 1));
    assert_eq!(skipped.iter().map(|s| s.tag.as_str()).collect::<Vec<_>>(), ["Bad / bad", "Bad / key"]);
    assert!(path.exists());

    let mut broken = template();
    broken["nope"] = json!(1);
    assert!(write_config(binary.as_ref(), &broken, &subs, None, &path).is_err());
    assert!(path.exists());
}

/// From 1.15 on the kernel does not start when it has to choose by itself what rule sets are downloaded through.
#[test]
fn says_what_rule_sets_are_downloaded_through() {
    let built = |last: &str, clients: Value, kind: &str| {
        let template = json!({
            "outbounds": [
                { "type": "direct", "tag": "DIRECT" },
                { "type": "selector", "tag": "ALL", "outbounds": ["DIRECT"], "nodes": {} },
            ],
            "http_clients": clients,
            "route": { "final": last, "rule_set": [{ "type": kind, "tag": "set", "url": "https://a.example/x.srs" }] },
        });
        build(&template, &subscriptions(&[("A", A)]), &[]).unwrap().config
    };
    let named = built("ALL", json!([]), "remote");
    assert_eq!(named["http_clients"], json!([{ "tag": "rule-sets", "detour": "ALL" }]));
    assert_eq!(named["route"]["default_http_client"], "rule-sets");
    // Those of the user stay, and without anything to download there is no need for one.
    let own = json!([{ "tag": "own" }]);
    assert_eq!(built("ALL", own.clone(), "remote")["http_clients"], own);
    assert_eq!(built("ALL", json!([]), "inline")["route"].get("default_http_client"), None);
    // The kernel refuses to go through one that does nothing.
    let template = json!({
        "outbounds": [{ "type": "direct", "tag": "DIRECT" }],
        "route": { "final": "DIRECT", "rule_set": [{ "type": "remote", "tag": "set", "url": "https://a.example/x.srs" }] },
    });
    assert_eq!(build(&template, &[], &[]).unwrap().config["http_clients"], json!([{ "tag": "rule-sets" }]));
}
