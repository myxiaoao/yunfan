use core_lib::config::{build, remove_tun};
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

/// Needs the kernel: `SING_BOX=/path/to/sing-box cargo test -- --ignored`.
#[test]
#[ignore]
fn invalid_node_does_not_break_the_rest() {
    let binary = std::env::var("SING_BOX").expect("SING_BOX");
    let bad = "ss://bad-cipher:p@a.example:1#bad\nvless://u@a.example:1?security=reality&pbk=zz#key";
    let subs = subscriptions(&[("Bad", bad), ("A", A)]);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    let (built, skipped) = write_config(binary.as_ref(), &template(), &subs, &path).unwrap();
    assert_eq!(built.nodes.len(), 3);
    assert_eq!(skipped.iter().map(|s| s.tag.as_str()).collect::<Vec<_>>(), ["Bad / bad", "Bad / key"]);
    assert!(path.exists());

    let mut broken = template();
    broken["nope"] = json!(1);
    assert!(write_config(binary.as_ref(), &broken, &subs, &path).is_err());
    assert!(path.exists());
}
