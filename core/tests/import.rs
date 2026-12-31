use core_lib::config::build;
use core_lib::groups::{self, Choice};
use core_lib::import::{Report, Wish, drop_sets, merge, read};
use core_lib::rule_groups;
use core_lib::rules::{self, list};
use core_lib::subscription::Store;
use serde_json::{Value, json};

fn template() -> Value {
    json!({
        "outbounds": [
            { "type": "direct", "tag": "DIRECT" },
            { "type": "selector", "tag": "NODE", "nodes": {} },
            { "type": "selector", "tag": "PROXY", "outbounds": ["NODE", "DIRECT"] },
        ],
        "route": {
            "rules": [
                { "action": "sniff" },
                { "domain_suffix": ["mine.example"], "action": "route", "outbound": "DIRECT", "group": "Own" },
            ],
            "rule_set": [{ "type": "remote", "tag": "goo", "format": "binary",
                "url": "https://raw.githubusercontent.com/MetaCubeX/meta-rules-dat/sing/geo/geosite/google.srs" }],
            "final": "PROXY",
        },
    })
}

fn import(text: &str, template: &mut Value, store: &mut Store) -> Report {
    merge(read(text).unwrap(), "file", &Wish::default(), template, store).unwrap()
}

/// Condition and target of each rule, in words.
fn shown(template: &Value) -> Vec<String> {
    list(template).into_iter().map(|r| format!("{} {} > {}", r.label, r.value, r.target)).collect()
}

const CLASH: &str = r#"
port: 7890
proxies:
  - { name: HK 01, type: trojan, server: a.example, port: 443, password: p }
  - { name: "JP (1)", type: trojan, server: b.example, port: 443, password: p }
  - { name: old, type: ssr, server: c.example, port: 1 }
proxy-providers:
  air: { type: http, url: "https://sub.example/x?token=1" }
proxy-groups:
  - { name: Main, type: select, proxies: [Auto, Some, DIRECT, "HK 01", "JP (1)"] }
  - { name: Auto, type: url-test, proxies: ["HK 01", "JP (1)"], url: "https://t.example", interval: 300 }
  - { name: Some, type: fallback, proxies: ["JP (1)"] }
  - { name: Air, type: select, use: [air], filter: "(?i)hk" }
  - { name: Ads, type: select, proxies: [REJECT, DIRECT] }
  - { name: PROXY, type: select, proxies: [Main] }
  - { name: Loop, type: select, proxies: [Pool] }
  - { name: Pool, type: select, proxies: [Loop] }
rule-providers:
  ads: { type: http, behavior: domain, url: "https://r.example/ads.yaml", format: yaml }
  apple: { type: http, behavior: domain, url: "https://x.example/meta-rules-dat/meta/geo/geosite/apple.mrs", format: mrs }
  bad: { type: http, behavior: domain, url: "https://r.example/bad.mrs", format: mrs }
rules:
  - DOMAIN-SUFFIX,mine.example,Main
  - RULE-SET,ads,Ads
  - RULE-SET,apple,DIRECT
  - RULE-SET,bad,DIRECT
  - GEOSITE,google,Air
  - GEOIP,CN,DIRECT,no-resolve
  - IP-CIDR,10.0.0.0/8,DIRECT,no-resolve
  - AND,((NETWORK,UDP),(DST-PORT,443)),REJECT
  - DST-PORT,8000-9000,Main
  - PROCESS-NAME,curl,PROXY
  - DOMAIN,x.example,Loop
  - SCRIPT,x,DIRECT
  - MATCH,Main
"#;

#[test]
fn adds_a_clash_config() {
    let (mut t, mut store) = (template(), Store::default());
    let report = import(CLASH, &mut t, &mut store);
    assert_eq!((report.name.as_str(), report.nodes, report.known, report.replaces), ("file", 2, 1, false));
    assert_eq!(report.subscriptions, ["air"]);
    let groups: Vec<&str> = report.groups.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(groups, ["Auto", "Some", "Air", "Main"]);
    // What is shown before is what comes in.
    let rules: Vec<String> = report.rule_list.iter().map(|r| format!("{} > {}", r.what, r.target)).collect();
    assert_eq!((rules.len(), rules.iter().all(|r| shown(&t).contains(r))), (report.rules, true), "{rules:?}");
    assert_eq!(report.sets, ["ads", "apple", "geoip-cn"]);
    assert_eq!(
        shown(&t),
        [
            "域名 mine.example > DIRECT",
            "规则集 ads > REJECT",
            "规则集 apple > DIRECT",
            "规则集 goo > Air",
            "规则集 geoip-cn > DIRECT",
            "IP 10.0.0.0/8 > DIRECT",
            "组合 协议 UDP 且 端口 443 > REJECT",
            "端口 8000–9000 > Main",
            "软件 curl > PROXY",
            "其他流量  > PROXY",
        ]
    );
    let sets = t["route"]["rule_set"].as_array().unwrap();
    assert_eq!(sets[1]["list"], true);
    assert!(sets[2]["url"].as_str().unwrap().ends_with("/sing/geo/geosite/apple.srs") && sets[2].get("list").is_none());

    // What was left out is said, and what it was.
    let skipped = |what: &str| report.skipped.iter().find(|s| s.what.contains(what)).map(|s| s.why.as_str());
    assert!(skipped("节点 old").unwrap().contains("ssr"));
    assert_eq!(skipped("策略组 Loop"), Some("互相包含"));
    assert!(skipped("RULE-SET,bad").unwrap().contains("mrs"));
    assert!(skipped("策略 Loop").is_some() && skipped("SCRIPT").is_some() && skipped("MATCH").is_some());
    assert_eq!(skipped("策略组 Some"), Some("改为选延迟最低的节点"));
    assert!(skipped("策略组 PROXY").unwrap().contains("同名"));

    // The groups hold what they did there.
    let all = groups::list(&t);
    let group = |name: &str| all.iter().find(|g| g.name == name).unwrap();
    assert_eq!(
        (group("Main").choice, group("Main").members.clone()),
        (Choice::User, vec!["Auto".into(), "Some".into(), "DIRECT".into()])
    );
    let config = build(&t, &store.subscriptions, &[]).unwrap().config;
    let made = |tag: &str| {
        config["outbounds"].as_array().unwrap().iter().find(|o| o["tag"] == tag).unwrap()["outbounds"].clone()
    };
    assert_eq!(made("Auto"), json!(["file / HK 01", "file / JP (1)"]));
    assert_eq!(made("Some"), json!(["file / JP (1)"]));
    assert_eq!(group("Air").nodes.as_ref().unwrap().subscriptions, ["air"]);

    // The same file again changes nothing but its own.
    let (before, nodes) = (t.clone(), store.subscriptions[0].nodes.len());
    let again = import(CLASH, &mut t, &mut store);
    assert_eq!((t, store.subscriptions.len(), store.subscriptions[0].nodes.len()), (before, 2, nodes));
    assert!(again.replaces && again.groups.is_empty() && again.sets.is_empty() && again.subscriptions.is_empty());
}

#[test]
fn follows_an_address_and_takes_the_rest_when_wanted() {
    let (mut t, mut store) = (template(), Store::default());
    let mut take = |takes_rest: bool| {
        let wish = Wish { from: "https://sub.example/me", follows: true, takes_rest };
        let report = merge(read(CLASH).unwrap(), "sub.example", &wish, &mut t, &mut store).unwrap();
        let stays = report.skipped.iter().any(|s| s.what.contains("MATCH"));
        (report.rest, report.follows, stays, t["route"]["final"].as_str().unwrap().to_owned())
    };
    assert_eq!(take(false), (Some("Main".into()), true, true, "PROXY".into()));
    assert_eq!(take(true), (Some("Main".into()), true, false, "Main".into()));
    // There is nothing left to offer.
    assert_eq!(take(false).0, None);
    // Its nodes are those of one subscription, which can be downloaded again.
    let own = &store.subscriptions[0];
    assert_eq!((store.subscriptions.len(), own.name.as_str(), own.is_manual()), (2, "sub.example", false));
    assert!(own.interval.is_some() && !own.is_due() && own.has_extras_in);
}

/// A config as a provider serves it: its nodes, some of them in a group, and one rule.
fn served(nodes: [&str; 2], rule: &str) -> String {
    let [a, b] = nodes;
    let node = |n: &str| format!("  - {{ name: {n}, type: trojan, server: a.example, port: 443, password: p }}\n");
    format!(
        "proxies:\n{}{}proxy-groups:\n  - {{ name: Pick, type: select, proxies: [{a}] }}\nrules:\n  - DOMAIN,{rule},Pick\n",
        node(a),
        node(b)
    )
}

#[test]
fn keeps_what_came_from_each_address_apart() {
    let (mut t, mut store) = (template(), Store::default());
    rules::add(&mut t, "domain", "mine.example", "DIRECT", "", "sub.example").unwrap();
    let bring = |t: &mut Value, store: &mut Store, url: &str, text: &str| {
        let wish = Wish { from: url, follows: true, takes_rest: false };
        merge(read(text).unwrap(), "sub.example", &wish, t, store).unwrap()
    };
    let group_of = |t: &Value, value: &str| list(t).into_iter().find(|r| r.value == value).map(|r| r.group);
    let (a, b) = ("https://sub.example/a", "https://sub.example/b");

    // The user's own group of that name stays, and so does what came from another address.
    let first = bring(&mut t, &mut store, a, &served(["HK1", "JP1"], "a.example"));
    assert_eq!((first.name.as_str(), first.rule_group.as_str(), first.nodes), ("sub.example", "sub.example 2", 2));
    let second = bring(&mut t, &mut store, b, &served(["HK1", "JP1"], "b.example"));
    assert_eq!((second.name.as_str(), second.replaces), ("sub.example 2", false));
    assert_eq!(group_of(&t, "mine.example").as_deref(), Some("sub.example"));

    // The same address again takes the place of what it brought, in the groups too.
    store.subscriptions[0].enabled = false;
    let again = bring(&mut t, &mut store, a, &served(["HK2", "JP1"], "c.example"));
    assert_eq!((again.replaces, again.nodes, store.subscriptions.len()), (true, 0, 2));
    assert_eq!((group_of(&t, "a.example"), group_of(&t, "c.example")), (None, Some("sub.example 2".into())));
    assert_eq!(group_of(&t, "b.example").as_deref(), Some("sub.example 2 2"));
    assert!(store.subscriptions[0].enabled && store.subscriptions[0].nodes[0].name == "HK2");
    let filter = |t: &Value| groups::list(t).pop().unwrap().nodes.unwrap().filter;
    assert!(again.picks_by_name && filter(&t) == "^(?:HK2)$");

    // Also under another name, from a new address of the provider, and when the subscription was removed.
    rule_groups::edit(&mut t, "sub.example 2", "Air", "").unwrap();
    assert!(rules::follow_address(&mut t, a, "https://sub.example/new").unwrap());
    let id = store.subscriptions[0].id.clone();
    store.edit(&id, "sub.example", Some("https://sub.example/new")).unwrap();
    let moved = bring(&mut t, &mut store, "https://sub.example/new", &served(["HK2", "JP1"], "d.example"));
    assert_eq!((moved.rule_group.as_str(), moved.replaces, moved.nodes), ("Air", true, 0));
    store.subscriptions.remove(0);
    let back = bring(&mut t, &mut store, "https://sub.example/new", &served(["HK3", "JP1"], "e.example"));
    assert_eq!((back.rule_group.as_str(), back.replaces, back.nodes), ("Air", true, 2));
    assert_eq!((group_of(&t, "c.example"), group_of(&t, "d.example")), (None, None));

    // What the user put elsewhere is theirs.
    let key = list(&t).into_iter().find(|r| r.value == "e.example").unwrap().key;
    rule_groups::assign(&mut t, &key, "sub.example").unwrap();
    bring(&mut t, &mut store, "https://sub.example/new", &served(["HK3", "JP1"], "f.example"));
    assert_eq!(group_of(&t, "e.example").as_deref(), Some("sub.example"));

    // A note leaves it one of the import, and a group that was edited or lost its subscription is renewed.
    let key = list(&t).into_iter().find(|r| r.value == "f.example").unwrap().key;
    rules::edit(&mut t, &key, Some(("domain", "f.example")), "mine").unwrap();
    let mut pick = groups::list(&t).pop().unwrap();
    pick.nodes.as_mut().unwrap().filter = "(?i)^(?:HK3)$".into();
    pick.nodes.as_mut().unwrap().subscriptions = vec!["Gone".into()];
    groups::save(&mut t, Some("Pick"), &pick).unwrap();
    bring(&mut t, &mut store, "https://sub.example/new", &served(["HK4", "JP1"], "g.example"));
    assert_eq!((group_of(&t, "f.example"), filter(&t).as_str()), (None, "^(?:HK4)$"));

    // A group that comes to hold all of the nodes follows them too.
    let all = served(["HK4", "JP4"], "f.example").replace("proxies: [HK4]", "proxies: [HK4, JP4]");
    assert!(!bring(&mut t, &mut store, "https://sub.example/new", &all).picks_by_name);
    assert_eq!(filter(&t), "");
}

#[test]
fn a_file_takes_the_place_of_itself_and_of_nothing_else() {
    let (mut t, mut store) = (template(), Store::default());
    store.add_manual("Ads", "trojan://p@a.example:443#mine").unwrap();
    rules::add(&mut t, "domain", "mine.example", "DIRECT", "", "Ads").unwrap();
    let text = |host: &str| format!("[Proxy]\nHK = trojan, a.example, 443, password=p\n[Rule]\nDOMAIN,{host},DIRECT\n");
    let mut bring = |from: &str, text: &str| {
        let wish = Wish { from, follows: false, takes_rest: false };
        let report = merge(read(text).unwrap(), "Ads", &wish, &mut t, &mut store).unwrap();
        (report.name, report.rule_group, report.replaces)
    };
    let as_said = |name: &str, group: &str, replaces: bool| (name.to_owned(), group.to_owned(), replaces);
    assert_eq!(bring("/a/Ads.conf", &text("a.example")), as_said("Ads 2", "Ads 2", false));
    assert_eq!(bring("/b/Ads.conf", &text("b.example")), as_said("Ads 3", "Ads 3", false));
    assert_eq!(bring("/a/Ads.conf", &text("c.example")), as_said("Ads 2", "Ads 2", true));
    let values: Vec<String> = list(&t).into_iter().map(|r| r.value).collect();
    assert!(["mine.example", "b.example", "c.example"].iter().all(|v| values.iter().any(|have| have == v)));
    assert!(!values.contains(&"a.example".to_owned()) && store.subscriptions.len() == 3);
    // The kernel would not start with what only the app reads.
    assert!(!build(&t, &store.subscriptions, &[]).unwrap().config.to_string().contains("\"from\""));
}

const SURGE: &str = r#"
[General]
dns-server = 1.1.1.1
[Proxy]
On = direct
HK = trojan, a.example, 443, password="p,1", sni=b.example // the first
Web = https, c.example, 8443, me, pw
VM = vmess, d.example, 443, username=0233d11c-15a4-47d3-ade3-48ffca0ce119, tls=true, ws=true, ws-path=/w, ws-headers=Host:e.example
Chained = trojan, a.example, 443, password=p, underlying-proxy=HK
[Proxy Group]
Pick = select, HK, On, policy-path=https://sub.example/s, policy-regex-filter=HK
[Rule]
# a comment
DOMAIN-SET,https://r.example/sites.txt,Pick
DOMAIN-SUFFIX,a.example,"Pick"
NOT,((DOMAIN,b.example)),On
USER-AGENT,Safari*,Pick
FINAL,Pick,dns-failed
[MITM]
hostname = *.example
"#;

#[test]
fn adds_a_surge_config() {
    let (mut t, mut store) = (template(), Store::default());
    let report = import(SURGE, &mut t, &mut store);
    assert_eq!((report.nodes, report.rules, report.sets.clone()), (4, 3, vec!["sites".to_owned()]));
    let nodes = &store.subscriptions[0].nodes;
    let node = |i: usize| nodes[i].outbound.as_ref().unwrap();
    assert_eq!((&node(0)["password"], &node(0)["tls"]["server_name"]), (&json!("p,1"), &json!("b.example")));
    assert_eq!(
        (&node(1)["type"], &node(1)["username"], &node(1)["tls"]["enabled"]),
        (&json!("http"), &json!("me"), &json!(true))
    );
    assert_eq!(node(2)["transport"], json!({ "type": "ws", "path": "/w", "headers": { "Host": "e.example" } }));
    let pick = groups::list(&t).pop().unwrap();
    assert_eq!(
        (pick.members, pick.nodes.unwrap().subscriptions),
        (vec!["DIRECT".to_owned()], vec!["Pick".to_owned(), "file".to_owned()])
    );
    assert_eq!(
        shown(&t)[1..4],
        ["规则集 sites > Pick", "域名 a.example > Pick", "组合 非（完整域名 b.example） > DIRECT"]
    );
    let why = |what: &str| report.skipped.iter().find(|s| s.what.contains(what)).unwrap().why.clone();
    assert!(why("USER-AGENT").contains("HTTPS") && why("[mitm]").contains("HTTPS"));
    assert_eq!(node(3)["detour"], "HK");
}

#[test]
fn a_config_that_is_kept_up_to_date_is_no_module() {
    let (mut t, mut store) = (template(), Store::default());
    let managed = format!("#!MANAGED-CONFIG https://sub.example/s interval=86400\n{SURGE}");
    assert_eq!(import(&managed, &mut t, &mut store).rest.as_deref(), Some("Pick"));
}

#[test]
fn adds_a_module_whose_policies_are_not_here() {
    let module = "#!name=Block Ads\n#!desc=x\n[Rule]\nDOMAIN-SUFFIX,ads.example,REJECT-TINYGIF\nDOMAIN,b.example,Other\n[Script]\na = type=http";
    let (mut t, mut store) = (template(), Store::default());
    let report = import(module, &mut t, &mut store);
    assert_eq!((report.name.as_str(), report.rules), ("Block Ads", 2));
    assert_eq!(shown(&t)[1..3], ["域名 ads.example > REJECT", "完整域名 b.example > PROXY"]);
    assert_eq!(list(&t)[1].group, "Block Ads");
    assert!(report.skipped.iter().any(|s| s.why.contains("改走 PROXY")));
}

#[test]
fn makes_few_rules_of_very_many() {
    let mut text = "rules:\n".to_owned();
    (0..1000).for_each(|i| {
        text += &format!("  - DOMAIN-SUFFIX,s{i}.example,{}\n", if i < 600 { "DIRECT" } else { "PROXY" })
    });
    let (mut t, mut store) = (template(), Store::default());
    assert_eq!(import(&text, &mut t, &mut store).rules, 1000);
    let rules = list(&t);
    assert_eq!(rules.len(), 4);
    assert!(rules[1].value.ends_with("、s29.example 等 600 个"));
}

#[test]
fn takes_out_sets_that_did_not_come() {
    let (mut t, mut store) = (template(), Store::default());
    import(CLASH, &mut t, &mut store);
    let before = list(&t).len();
    assert_eq!(drop_sets(&mut t, &["ads".into()]).unwrap(), 1);
    assert_eq!((list(&t).len(), t["route"]["rule_set"].as_array().unwrap().len()), (before - 1, 3));
}

#[test]
fn refuses_what_is_no_config() {
    for text in ["", "hello", "<html></html>", "a: 1", "proxies: []", "[General]\nx = 1", "{}"] {
        assert!(read(text).is_err(), "{text}");
    }
}

#[test]
fn starts_a_group_where_the_file_does() {
    let text = "proxies:\n  - { name: US, type: trojan, server: a.example, port: 443, password: p }\n  - { name: HK, type: trojan, server: b.example, port: 443, password: p }\n  - { name: WG, type: wireguard, server: c.example, port: 1 }\n\
        proxy-groups:\n  - { name: AI, type: select, proxies: [HK, DIRECT, WG] }\n  - { name: Home, type: select, proxies: [DIRECT, HK] }\n  - { name: Gone, type: select, proxies: [WG, DIRECT] }\n\
        rules:\n  - DOMAIN,ai.example,AI\n  - DOMAIN,gone.example,Gone\n";
    let (mut t, mut store) = (template(), Store::default());
    let report = import(text, &mut t, &mut store);
    let members = |t: &Value, store: &Store, name: &str| {
        let config = build(t, &store.subscriptions, &[]).unwrap().config;
        config["outbounds"].as_array().unwrap().iter().find(|o| o["tag"] == name).map(|o| o["outbounds"].clone())
    };
    // The kernel uses the first, until somebody chooses.
    assert_eq!(members(&t, &store, "AI"), Some(json!(["file / HK", "DIRECT"])));
    assert_eq!(members(&t, &store, "Home"), Some(json!(["DIRECT", "file / HK"])));
    // Neither does it go directly when the file comes in again, and what the user added stays.
    let from_file = store.subscriptions[0].id.clone();
    store.add_nodes(&from_file, "trojan://p@d.example:443#mine").unwrap();
    import(text, &mut t, &mut store);
    assert_eq!(members(&t, &store, "AI"), Some(json!(["file / HK", "DIRECT"])));
    let names: Vec<_> = store.subscriptions[0].nodes.iter().map(|n| n.name.as_str()).collect();
    assert_eq!(names, ["US", "HK", "mine"]);
    // Also one with the name of one in the file, which itself is not the user's.
    let nodes =
        |store: &Store| store.subscriptions[0].nodes.iter().map(|n| n.name.clone()).collect::<Vec<_>>().join(" ");
    let mut other = store.clone();
    other.add_nodes(&from_file, "trojan://p@e.example:443#HK").unwrap();
    for _ in 0..2 {
        import(text, &mut t.clone(), &mut other);
        assert_eq!(nodes(&other), "US HK mine HK");
    }
    other.remove_node(&from_file, 3, "HK").unwrap();
    import(text, &mut t.clone(), &mut other);
    assert_eq!(nodes(&other), "US HK mine");
    // What has no node left would go directly, so it does not come in, and neither do its rules.
    assert_eq!(members(&t, &store, "Gone"), None);
    assert!(!shown(&t).iter().any(|r| r.contains("gone.example")));
    assert!(report.skipped.iter().any(|s| s.what.contains("Gone")));
    assert_eq!(report.groups[0].members, ["HK", "DIRECT"]);
    // It follows a new name, and goes on with another node rather than directly.
    let id = store.subscriptions[0].id.clone();
    store.edit(&id, "B", None).unwrap();
    assert!(groups::rename_subscription(&mut t, "file", "B"));
    assert_eq!(members(&t, &store, "AI"), Some(json!(["B / HK", "DIRECT"])));
    // What the user makes of the group counts.
    let group = groups::list(&t).into_iter().find(|g| g.name == "AI").unwrap();
    groups::save(&mut t, Some("AI"), &group).unwrap();
    assert_eq!(members(&t, &store, "AI"), Some(json!(["DIRECT", "B / HK"])));
    import(text, &mut t, &mut store);
    assert_eq!(members(&t, &store, "AI"), Some(json!(["DIRECT", "B / HK"])));
}

#[test]
fn leaves_out_the_nodes_the_file_does() {
    let text = "proxies:\n  - { name: US 01, type: trojan, server: a.example, port: 443, password: p }\n  - { name: HK 01, type: trojan, server: b.example, port: 443, password: p }\n  - { name: US HK, type: trojan, server: c.example, port: 443, password: p }\n\
        proxy-providers:\n  air: { type: http, url: 'https://sub.example/x' }\n\
        proxy-groups:\n  - { name: Out, type: url-test, include-all: true, exclude-filter: 'HK`TW' }\n  - { name: Both, type: url-test, include-all: true, filter: US, exclude-filter: HK, exclude-type: ss }\n  - { name: Mixed, type: select, proxies: [US 01], use: [air] }\n  - { name: Odd, type: select, include-all: true, exclude-filter: '(' }\n\
        rules:\n  - DOMAIN,a.example,Out\n";
    let (mut t, mut store) = (template(), Store::default());
    let report = import(text, &mut t, &mut store);
    let config = build(&t, &store.subscriptions, &[]).unwrap().config;
    let members = |name: &str| {
        config["outbounds"].as_array().unwrap().iter().find(|o| o["tag"] == name).unwrap()["outbounds"].clone()
    };
    assert_eq!((members("Out"), members("Both")), (json!(["file / US 01"]), json!(["file / US 01"])));
    // One node of the file is no reason to have all of them.
    assert_eq!(members("Mixed"), json!(["file / US 01"]));
    let told = |what: &str| report.skipped.iter().any(|s| s.what.contains(what));
    assert!(told("Both") && told("Odd") && !told("Out"));
}

#[test]
fn brings_rules_back_where_the_user_put_them() {
    let (mut t, mut store) = (template(), Store::default());
    let text = "rules:\n  - DOMAIN,a.example,DIRECT\n  - DOMAIN,b.example,DIRECT\n";
    import(text, &mut t, &mut store);
    let keys: Vec<String> = list(&t).into_iter().map(|r| r.key).collect();
    // The user's own rule goes after them.
    rules::move_before(&mut t, &keys[0], None).unwrap();
    let before = shown(&t);
    assert!(before[2].contains("mine.example"));
    assert!(import(text, &mut t, &mut store).replaces);
    assert_eq!(shown(&t), before);
    // Nor does one come back on that the user turned off.
    let key = list(&t)[0].key.clone();
    rules::set_on(&mut t, &key, false).unwrap();
    import(text, &mut t, &mut store);
    assert_eq!(list(&t).iter().map(|r| r.on).collect::<Vec<_>>(), [false, true, true, true]);
}

#[test]
fn keeps_rules_off_that_come_as_one() {
    let (mut t, mut store) = (template(), Store::default());
    let text = |n: usize| {
        "rules:\n".to_owned() + &(0..n).map(|i| format!("  - DOMAIN,d{i}.example,DIRECT\n")).collect::<String>()
    };
    import(&text(300), &mut t, &mut store);
    let key = list(&t).into_iter().find(|r| r.value == "d5.example").unwrap().key;
    rules::set_on(&mut t, &key, false).unwrap();
    let sizes = |t: &Value| -> Vec<(usize, bool)> {
        let all = t["route"]["rules"].as_array().unwrap().iter().filter(|r| r["domain"].is_array());
        all.map(|r| (r["domain"].as_array().unwrap().len(), r["off"] != true)).collect()
    };
    import(&text(301), &mut t, &mut store);
    assert_eq!(sizes(&t), [(5, true), (1, false), (295, true)]);
    // So does one that is of many, when there are more of them.
    let key = list(&t).into_iter().find(|r| r.value == "d5.example").unwrap().key;
    rules::set_on(&mut t, &key, true).unwrap();
    let key = list(&t).into_iter().find(|r| r.value.contains("d6.example")).unwrap().key;
    rules::set_on(&mut t, &key, false).unwrap();
    import(&text(302), &mut t, &mut store);
    assert_eq!(sizes(&t), [(6, true), (295, false), (1, true)]);
}

#[test]
fn brings_a_rule_that_another_stands_for_only_for_a_while() {
    let (mut t, mut store) = (template(), Store::default());
    let text = "rules:\n  - DOMAIN,a.example,DIRECT\n";
    import(text, &mut t, &mut store);
    rules::add_until(&mut t, "domain", "a.example", "PROXY", "", u64::MAX).unwrap();
    import(text, &mut t, &mut store);
    let ways: Vec<String> = list(&t).into_iter().filter(|r| r.value == "a.example").map(|r| r.target).collect();
    assert_eq!(ways, ["PROXY", "DIRECT"]);
}

#[test]
fn refuses_surge_nodes_that_would_lose_their_guard() {
    let text = "[Proxy]\npin = trojan, a.example, 443, password=p, skip-cert-verify=true, server-cert-fingerprint-sha256=AABB\n\
        shadow = ss, a.example, 443, encrypt-method=aes-128-gcm, password=p, shadow-tls-password=x, shadow-tls-sni=b.example\n\
        hidden = trojan, a.example, 443, password=p, shadow-tls-password=x, shadow-tls-sni=b.example\n\
        snell = snell, a.example, 443, psk=p, version=5, obfs=http, obfs-host=b.example\n\
        hy = hysteria2, a.example, 443, password=p, salamander-password=x\n[Rule]\nDOMAIN,a.example,DIRECT\n";
    let (mut t, mut store) = (template(), Store::default());
    let report = import(text, &mut t, &mut store);
    let skipped = |name: &str| report.skipped.iter().any(|s| s.what.ends_with(name));
    assert!(skipped("pin") && skipped("hidden") && !skipped("hy"));
    let node = |i: usize| store.subscriptions[0].nodes[i].outbound.as_ref().unwrap();
    let (shadow, snell, hy) = (node(0), node(1), node(2));
    assert_eq!((&shadow["shadow_tls"]["version"], &shadow["shadow_tls"]["password"]), (&json!(2), &json!("x")));
    assert_eq!((&snell["version"], &snell["obfs_mode"], &snell["psk"]), (&json!(4), &json!("http"), &json!("p")));
    assert_eq!(hy["obfs"], json!({ "type": "salamander", "password": "x" }));
}
