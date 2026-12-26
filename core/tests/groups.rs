use core_lib::groups::{
    Choice, Group, Nodes, Place, Places, add_nodes, choices, list, place, preview, remove, rename_subscription, save,
};
use core_lib::subscription::Store;
use serde_json::{Value, json};

fn template() -> Value {
    json!({
        "dns": { "servers": [{ "type": "https", "tag": "NODE", "server": "1.1.1.1", "detour": "NODE" }], "final": "NODE" },
        "outbounds": [
            { "type": "direct", "tag": "DIRECT" },
            { "type": "selector", "tag": "NODE", "nodes": {}, "interrupt_exist_connections": true },
            { "type": "selector", "tag": "PROXY", "outbounds": ["NODE", "AUTO", "DIRECT"], "default": "NODE" },
            { "type": "selector", "tag": "TV", "outbounds": ["PROXY"] },
            { "type": "selector", "tag": "GLOBAL", "nodes": {} },
            { "type": "urltest", "tag": "AUTO", "nodes": { "filter": "HK", "subscriptions": ["A"] }, "url": "https://t.example", "interval": "5m", "tolerance": 20 },
        ],
        "http_clients": [{ "tag": "rules", "detour": "PROXY" }],
        "route": {
            "final": "PROXY",
            "rule_set": [{ "type": "local", "tag": "TV", "path": "tv.srs" }],
            "rules": [
                { "domain_suffix": ["NODE"], "action": "route", "outbound": "NODE" },
                { "rule_set": ["TV"], "action": "route", "outbound": "TV" },
            ],
        },
    })
}

fn group(name: &str, members: &[&str], nodes: Option<Nodes>) -> Group {
    let members = members.iter().map(|m| m.to_string()).collect();
    Group { name: name.into(), choice: Choice::User, members, nodes, locked: false }
}

#[test]
fn lists_groups_with_what_they_hold() {
    let groups = list(&template());
    assert_eq!(groups.len(), 5);
    assert_eq!(groups[0], group("NODE", &[], Some(Nodes::default())));
    assert_eq!(groups[1], group("PROXY", &["NODE", "AUTO", "DIRECT"], None));
    let nodes = Nodes { filter: "HK".into(), subscriptions: vec!["A".into()], ..Nodes::default() };
    assert_eq!(groups[4], Group { choice: Choice::Delay, ..group("AUTO", &[], Some(nodes)) });
    assert_eq!(choices(&template())[0], "DIRECT");
}

#[test]
fn lets_groups_hold_all_nodes_too() {
    let mut t = template();
    let before = list(&t);
    add_nodes(&mut t, &["PROXY".into(), "TV".into(), "AUTO".into()]).unwrap();
    let after = list(&t);
    assert_eq!(after[1], group("PROXY", &["NODE", "AUTO", "DIRECT"], Some(Nodes::default())));
    assert_eq!(after[2], group("TV", &["PROXY"], Some(Nodes::default())));
    // One that holds some nodes keeps to those, and what the user chose first stays so.
    assert_eq!(after[4], before[4]);
    assert_eq!(t["outbounds"][2]["default"], "NODE");
    let mut store = Store::default();
    store.add_manual("A", "trojan://p@a.example:1#HK").unwrap();
    let built = core_lib::config::build(&t, &store.subscriptions, &[]).unwrap().config;
    let tv = built["outbounds"].as_array().unwrap().iter().find(|o| o["tag"] == "TV").unwrap();
    assert_eq!(tv["outbounds"], json!(["PROXY", "A / HK"]));
    assert!(add_nodes(&mut t, &["none".into()]).is_err());
}

#[test]
fn a_new_name_is_followed_everywhere_but_not_in_other_things_of_that_name() {
    let mut t = template();
    save(&mut t, Some("NODE"), &group("节点", &[], Some(Nodes::default()))).unwrap();
    assert_eq!(t["outbounds"][1]["tag"], "节点");
    assert_eq!(t["outbounds"][2]["outbounds"], json!(["节点", "AUTO", "DIRECT"]));
    assert_eq!(t["outbounds"][2]["default"], "节点");
    assert_eq!(t["route"]["rules"][0], json!({ "domain_suffix": ["NODE"], "action": "route", "outbound": "节点" }));
    let server = &t["dns"]["servers"][0];
    assert_eq!(
        (&server["tag"], &server["detour"], &t["dns"]["final"]),
        (&json!("NODE"), &json!("节点"), &json!("NODE"))
    );
    save(&mut t, Some("PROXY"), &group("P", &["节点"], None)).unwrap();
    assert_eq!((&t["route"]["final"], &t["http_clients"][0]["detour"]), (&json!("P"), &json!("P")));
}

#[test]
fn adds_groups_of_both_kinds_and_changes_one_into_the_other() {
    let mut t = template();
    let nodes = Nodes { filter: "(?i)jp".into(), subscriptions: vec!["B".into()], ..Nodes::default() };
    save(&mut t, None, &Group { choice: Choice::Delay, ..group("JP", &[], Some(nodes)) }).unwrap();
    let added = t["outbounds"][6].clone();
    assert_eq!(added["nodes"], json!({ "filter": "(?i)jp", "subscriptions": ["B"] }));
    // It is tested as the other automatic group is.
    assert_eq!((&added["interval"], &added["tolerance"]), (&json!("300s"), &json!(20)));
    save(&mut t, Some("JP"), &group("JP", &["AUTO"], None)).unwrap();
    let kept = json!({ "type": "selector", "tag": "JP", "interrupt_exist_connections": true, "outbounds": ["AUTO"] });
    assert_eq!(t["outbounds"][6], kept);
}

#[test]
fn refuses_what_the_kernel_would_not_start_with() {
    let error = |old: Option<&str>, g: Group| save(&mut template(), old, &g).unwrap_err().to_string();
    let any = || Some(Nodes::default());
    assert!(error(None, group(" ", &[], any())).contains("请填写"));
    assert!(error(None, group("NODE", &[], any())).contains("同名"));
    assert!(error(None, group("DIRECT", &[], any())).contains("同名"));
    assert!(error(None, group("REJECT", &[], any())).contains("不能使用"));
    assert!(error(None, group("A / HK", &[], any())).contains("不能使用"));
    assert!(error(None, group("X", &[], None)).contains("至少一个"));
    assert!(error(None, group("X", &["Y"], None)).contains("没有策略组「Y」"));
    assert!(error(Some("GLOBAL"), group("G", &[], any())).contains("全局代理"));
    assert!(error(Some("NODE"), group("NODE", &["TV"], any())).contains("NODE → TV → PROXY → NODE"));
    assert!(error(Some("TV"), group("TV", &["TV"], None)).contains("TV → TV"));
}

#[test]
fn removes_only_what_nothing_uses() {
    let mut t = template();
    let error = |t: &mut Value, name: &str| remove(t, name).unwrap_err().to_string();
    let used = error(&mut t, "NODE");
    assert!(used.contains("1 条规则") && used.contains("「PROXY」") && used.contains("DNS"), "{used}");
    assert!(error(&mut t, "PROXY").contains("规则集下载"));
    assert!(error(&mut t, "GLOBAL").contains("全局代理"));
    assert!(error(&mut t, "DIRECT").contains("没有策略组"));
    t["route"]["rules"].as_array_mut().unwrap().pop();
    remove(&mut t, "TV").unwrap();
    assert_eq!(list(&t).len(), 4);
}

#[test]
fn previews_the_nodes_and_follows_a_subscription() {
    let mut store = Store::default();
    store.add_manual("A", "trojan://p@a.example:443#HK 1\ntrojan://p@b.example:443#JP").unwrap();
    store.add_manual("B", "trojan://p@c.example:443#hk 2").unwrap();
    let names = |filter: &str, subscriptions: &[&str]| {
        let subscriptions = subscriptions.iter().map(|s| s.to_string()).collect();
        preview(
            &store.subscriptions,
            &Nodes { filter: filter.into(), subscriptions, ..Nodes::default() },
            &Places::new(),
        )
    };
    assert_eq!(names("(?i)hk", &[]).unwrap(), ["A / HK 1", "B / hk 2"]);
    assert_eq!(names("", &["A"]).unwrap(), ["A / HK 1", "A / JP"]);
    assert!(names("(", &[]).unwrap_err().to_string().contains("正则"));

    let mut t = template();
    assert!(rename_subscription(&mut t, "A", "C"));
    assert!(!rename_subscription(&mut t, "A", "C"));
    assert_eq!(t["outbounds"][5]["nodes"]["subscriptions"], json!(["C"]));
}

#[test]
fn takes_nodes_by_where_they_come_out() {
    let mut store = Store::default();
    let nodes = "trojan://p@a.example:443#one\ntrojan://p@b.example:443#two\ntrojan://p@c.example:443#new";
    store.add("A", "https://a.example").unwrap().nodes = core_lib::parse::parse(nodes).unwrap();
    let place_of = |country: &str, services: &[&str]| Place {
        country: country.into(),
        services: services.iter().map(|s| s.to_string()).collect(),
    };
    let places = Places::from([
        ("A / one".into(), place_of("JP", &["Netflix"])),
        ("A / two".into(), place_of("US", &["Netflix", "Claude"])),
    ]);
    let wanted =
        |countries: &[&str]| Nodes { countries: countries.iter().map(|c| c.to_string()).collect(), ..Nodes::default() };
    let pick = |countries: &[&str]| preview(&store.subscriptions, &wanted(countries), &places).unwrap();
    assert_eq!(pick(&["JP"]), ["A / one"]);
    assert_eq!(pick(&["US", "JP"]), ["A / one", "A / two"]);
    assert_eq!(pick(&["HK"]), [""; 0]);
    assert_eq!(pick(&[]).len(), 3);
    let by = |countries: &[&str], services: &[&str]| {
        let services = services.iter().map(|s| s.to_string()).collect();
        preview(&store.subscriptions, &Nodes { services, ..wanted(countries) }, &places).unwrap()
    };
    // One that was not looked at is in none.
    assert_eq!(by(&[], &["Netflix"]), ["A / one", "A / two"]);
    assert_eq!(by(&[], &["Claude", "Netflix"]), ["A / two"]);
    assert_eq!(by(&["JP"], &["Claude"]), [""; 0]);

    let mut t = template();
    save(&mut t, None, &group("日本", &[], Some(wanted(&["JP"])))).unwrap();
    assert_eq!(list(&t).pop().unwrap().nodes, Some(wanted(&["JP"])));
    place(&mut t, &places);
    let config = core_lib::config::build(&t, &store.subscriptions, &[]).unwrap().config;
    let made = config["outbounds"].as_array().unwrap().iter().find(|o| o["tag"] == "日本").unwrap();
    assert_eq!(made["outbounds"], json!(["A / one"]));
}

#[test]
fn marks_a_group_for_the_fastest_download() {
    let mut t = template();
    let fast = Group { choice: Choice::Speed, ..group("Fast", &[], Some(Nodes::default())) };
    save(&mut t, None, &fast).unwrap();
    assert_eq!(list(&t).pop().unwrap(), fast);
    // The kernel sees one that the user would choose in.
    let config = core_lib::config::build(&t, &[], &[]).unwrap().config;
    let made = config["outbounds"].as_array().unwrap().iter().find(|o| o["tag"] == "Fast").unwrap();
    assert_eq!((&made["type"], made.get("pick")), (&json!("selector"), None));
    save(&mut t, Some("Fast"), &Group { choice: Choice::User, ..fast }).unwrap();
    assert_eq!(list(&t).pop().unwrap().choice, Choice::User);
}

#[test]
fn a_locked_group_never_leads_out_directly() {
    let mut t = template();
    let build = |t: &Value| core_lib::config::build(t, &[], &[]).map(|b| b.config);
    let members = |config: &Value, name: &str| {
        let group = config["outbounds"].as_array().unwrap().iter().find(|o| o["tag"] == name).unwrap().clone();
        assert_eq!(group.get("locked"), None);
        group["outbounds"].clone()
    };
    // PROXY can go directly, and so can what goes there.
    let locked = Group { locked: true, ..group("AI", &["DIRECT", "PROXY", "TV", "NODE"], None) };
    save(&mut t, None, &locked).unwrap();
    assert_eq!(list(&t).pop().unwrap(), locked);
    assert_eq!(members(&build(&t).unwrap(), "AI"), json!(["NODE"]));
    save(&mut t, Some("AI"), &Group { members: vec!["PROXY".into()], ..locked.clone() }).unwrap();
    assert_eq!(members(&build(&t).unwrap(), "AI"), json!(["NO-NODE"]));
    // The modes would mean nothing.
    t["route"]["final"] = json!("AI");
    assert!(build(&t).unwrap_err().to_string().contains("不能锁定"));
    save(&mut t, Some("AI"), &Group { locked: false, ..locked }).unwrap();
    // Without any node, only the group that holds none is left out.
    assert_eq!(members(&build(&t).unwrap(), "AI"), json!(["DIRECT", "PROXY", "TV"]));
}

#[test]
fn takes_chains_of_a_subscription() {
    let node = |name: &str, entry: &str| {
        let through = if entry.is_empty() { String::new() } else { format!(", dialer-proxy: {entry}") };
        format!("  - {{ name: {name}, type: trojan, server: {name}.example, port: 443, password: p{through} }}\n")
    };
    let nodes = [("in", ""), ("out", "in"), ("third", "out"), ("group", "Relay"), ("self", "self")];
    let body: String = nodes.iter().map(|(name, entry)| node(name, entry)).collect();
    let mut store = Store::default();
    let sub = store.add("A", "https://a.example").unwrap();
    sub.nodes = core_lib::parse::parse(&format!("proxies:\n{body}")).unwrap();
    let why = |i: usize| sub.nodes[i].outbound.as_ref().unwrap_err().clone();
    assert!(why(2).contains("本身就是链式节点") && why(3).contains("Relay") && why(4).contains("本身就是链式节点"));
    let id = sub.id.clone();

    // The entry goes by the name of its subscription, also after that has another one.
    let made = |store: &Store, skipped: &[core_lib::config::Skipped]| {
        let built = core_lib::config::build(&template(), &store.subscriptions, skipped).unwrap();
        let detours = built.config["outbounds"].as_array().unwrap().iter().take(built.nodes.len());
        detours.map(|o| (o["tag"].clone(), o["detour"].clone())).collect::<Vec<_>>()
    };
    assert_eq!(made(&store, &[]), [(json!("A / in"), json!(null)), (json!("A / out"), json!("A / in"))]);
    store.edit(&id, "B", None).unwrap();
    assert_eq!(made(&store, &[])[1], (json!("B / out"), json!("B / in")));
    // One that has an entry already is no end of another chain.
    assert!(store.add_chain("", "B / in", "B / out").is_err());
    // An entry the kernel refuses takes the other along, and never leaves it to go directly.
    let refused = [core_lib::config::Skipped { tag: "B / in".into(), reason: "x".into() }];
    assert_eq!(made(&store, &refused), []);
    assert_eq!(core_lib::config::broken_chains(&store.subscriptions, &refused)[0].tag, "B / out");

    let singbox = r#"{"outbounds":[{"type":"shadowtls","tag":"tls","server":"h","server_port":1},
        {"type":"shadowsocks","tag":"ss","method":"aes-128-gcm","password":"p","detour":"tls"},
        {"type":"trojan","tag":"x","server":"h","server_port":1,"password":"p","detour":"direct"}]}"#;
    let nodes = core_lib::parse::parse(singbox).unwrap();
    assert!(nodes[1].outbound.as_ref().unwrap()["detour"] == "tls" && nodes[2].outbound.is_err());
}

#[test]
fn chains_follow_their_nodes() {
    let mut store = Store::default();
    let nodes = "trojan://p@a.example:443#in\ntrojan://p@b.example:443#out";
    store.add("A", "https://a.example").unwrap().nodes = core_lib::parse::parse(nodes).unwrap();
    assert!(store.add_chain("", "A / in", "A / in").is_err() && store.add_chain("", "A / in", "gone").is_err());
    store.add_chain("", "A / in", "A / out").unwrap();
    store.add_chain("both", "A / out", "A / in").unwrap();
    // A chain is no end of another.
    assert!(store.add_chain("", "A / in", "链式 / both").is_err());
    let made = |store: &Store, name: &str| {
        let built = core_lib::config::build(&template(), &store.subscriptions, &[]).unwrap();
        built.config["outbounds"].as_array().unwrap().iter().find(|o| o["tag"] == name).cloned()
    };
    let chain = made(&store, "链式 / in → out").unwrap();
    assert_eq!((&chain["server"], &chain["detour"]), (&json!("b.example"), &json!("A / in")));

    let id = store.subscriptions[0].id.clone();
    store.edit(&id, "B", None).unwrap();
    assert_eq!(made(&store, "链式 / in → out").unwrap()["detour"], "B / in");
    // Without an end there is no chain, and it says so.
    store.hide(&id, "in", true).unwrap();
    assert!(made(&store, "B / in").is_none() && made(&store, "链式 / in → out").is_none());
    let broken = core_lib::config::broken_chains(&store.subscriptions, &[]);
    assert!(broken.len() == 2 && broken[0].reason.contains("B / in"), "{broken:?}");
    store.hide(&id, "in", false).unwrap();
    assert!(made(&store, "链式 / both").is_some());
}
