use core_lib::config::{build, is_added};
use core_lib::groups;
use core_lib::lan::Login;
use core_lib::options;
use core_lib::parse::parse;
use core_lib::ports::{Limit, Port, list, remove, save, step_back};
use core_lib::rules::{add_modes, explain, make, parts_of};
use core_lib::subscription::Store;
use serde_json::{Value, json};

fn template() -> Value {
    json!({
        "inbounds": [{ "type": "mixed", "tag": "in", "listen_port": 7890 }],
        "outbounds": [
            { "type": "direct", "tag": "DIRECT" },
            { "type": "selector", "tag": "NODE", "nodes": {} },
            { "type": "selector", "tag": "TV", "outbounds": ["NODE"] },
        ],
        "route": { "rules": [{ "action": "sniff" }, { "port": [22], "outbound": "DIRECT" }], "final": "NODE" },
    })
}

fn port(port: u16, outbound: &str) -> Port {
    Port {
        port,
        outbound: outbound.into(),
        rules: vec![],
        note: " work ".into(),
        login: None,
        limit: Limit::default(),
        to: None,
        inner: None,
    }
}

#[test]
fn keeps_one_port_for_each_number() {
    let mut t = template();
    save(&mut t, None, &port(7901, "TV")).unwrap();
    save(&mut t, None, &port(7902, "A / n")).unwrap();
    for (old, wrong) in
        [(None, port(80, "TV")), (None, port(7890, "TV")), (None, port(7901, "TV")), (None, port(7903, ""))]
    {
        assert!(save(&mut t, old, &wrong).is_err(), "{wrong:?}");
    }
    assert!(save(&mut t, Some(7901), &port(7902, "TV")).is_err());
    assert!(options::set_port(&mut t, 7901).is_err());
    save(&mut t, Some(7901), &port(7901, "NODE")).unwrap();
    save(&mut t, Some(7901), &port(7904, "NODE")).unwrap();
    let all = list(&t);
    assert_eq!((all[0].port, all[0].outbound.as_str(), all[0].note.as_str()), (7904, "NODE", "work"));
    remove(&mut t, 7904).unwrap();
    remove(&mut t, 7902).unwrap();
    assert_eq!(t, template());
}

#[test]
fn leads_one_way_before_rules_and_modes() {
    let mut store = Store::default();
    store.add("A", "https://a.example").unwrap().nodes = parse("trojan://p@a.example:443#n").unwrap();
    let mut t = template();
    for (number, outbound) in [(7901, "TV"), (7902, "A / n"), (7903, "A / gone")] {
        save(&mut t, None, &port(number, outbound)).unwrap();
    }
    add_modes(&mut t).unwrap();
    let config = build(&t, &store.subscriptions, &[]).unwrap().config;
    assert!(config.get("ports").is_none());
    let inbounds = config["inbounds"].as_array().unwrap();
    assert_eq!(options::port(&config), Some(7890));
    assert_eq!(inbounds[1], json!({ "type": "mixed", "tag": "port-7901", "listen": "127.0.0.1", "listen_port": 7901 }));
    let rules = config["route"]["rules"].as_array().unwrap();
    assert_eq!(rules[0], json!({ "inbound": ["port-7901"], "action": "route", "outbound": "TV" }));
    assert_eq!(rules[1]["outbound"], "A / n");
    // What is not there any more takes nothing.
    assert_eq!(rules[2], json!({ "inbound": ["port-7903"], "action": "reject" }));
    assert_eq!(rules.iter().filter(|r| is_added(r)).count(), 3);
    assert_eq!(rules[3], json!({ "action": "sniff" }));
    assert_eq!(explain("inbound=port-7901 => route(TV)"), "代理端口 7901");
}

#[test]
fn has_rules_of_its_own() {
    let mut t = template();
    let rule = |kind: &str, value: &str, target: &str| make(&template(), kind, value, target).unwrap();
    let rules = vec![
        rule("domain_suffix", "a.example", "DIRECT"),
        rule("ip_cidr", "10.0.0.0/8", "TV"),
        rule("domain", "b.example", "REJECT"),
        rule("port", "443", "A / gone"),
    ];
    assert_eq!(parts_of(&rules[0]), Some(("domain_suffix".into(), "a.example".into(), "DIRECT".into())));
    // Without a way for the rest, that goes on to the user's other rules.
    save(&mut t, None, &Port { rules, ..port(7901, "") }).unwrap();
    assert!(save(&mut t, None, &port(7902, "")).is_err());
    let config = build(&t, &[], &[]).unwrap().config;
    let steps = &config["route"]["rules"].as_array().unwrap()[1..];
    assert_eq!(
        steps[0],
        json!({ "domain_suffix": ["a.example"], "action": "route", "outbound": "DIRECT", "inbound": ["port-7901"] })
    );
    assert_eq!(steps[1], json!({ "inbound": ["port-7901"], "action": "resolve" }));
    assert_eq!(
        (&steps[2]["outbound"], &steps[3]["action"], &steps[4]["action"]),
        (&json!("TV"), &json!("reject"), &json!("reject"))
    );
    assert_eq!((steps[4].get("outbound"), &steps[5]), (None, &json!({ "action": "sniff" })));
    assert!(groups::remove(&mut t, "TV").unwrap_err().to_string().contains("端口 7901"));
    assert_eq!(explain("inbound=port-7901 domain_suffix=a.example => route(DIRECT)"), "代理端口 7901：域名 a.example");
}

#[test]
fn leads_to_one_address() {
    let mut t = template();
    let with = |to: &str| Port { to: Some(to.into()), ..port(7902, "DIRECT") };
    save(&mut t, None, &with(" db.example.com:5432 ")).unwrap();
    let config = build(&t, &[], &[]).unwrap().config;
    let inbound = config["inbounds"].as_array().unwrap().iter().find(|i| i["listen_port"] == 7902).unwrap();
    assert_eq!((&inbound["type"], &inbound["listen"]), (&json!("direct"), &json!("127.0.0.1")));
    assert_eq!((&inbound["override_address"], &inbound["override_port"]), (&json!("db.example.com"), &json!(5432)));
    save(&mut t, Some(7902), &with("[2001:db8::1]:22")).unwrap();
    // Nothing means a proxy, and what cannot be one address is refused.
    for wrong in ["db.example.com", "https://a.example:1", "a.example:0", ":5", "2001:db8::1:22", "127.0.0.1:7902"] {
        assert!(save(&mut t, Some(7902), &with(wrong)).is_err(), "{wrong}");
    }
    save(&mut t, Some(7902), &with("")).unwrap();
    assert_eq!(list(&t)[0].to, None);
}

#[test]
fn leads_there_over_udp_with_a_limit() {
    let mut t = template();
    let limit = Limit { down: 8.0, up: 0.0 };
    save(&mut t, None, &Port { to: Some("db.example.com:53".into()), limit, ..port(7901, "TV") }).unwrap();
    step_back(&mut t, |port| Ok(port + 1000)).unwrap();
    let config = build(&t, &[], &[]).unwrap().config;
    let (udp, tcp) = (&config["inbounds"][1], &config["inbounds"][2]);
    assert_eq!(
        (&udp["listen_port"], &udp["network"], &udp["listen"]),
        (&json!(7901), &json!("udp"), &json!("127.0.0.1"))
    );
    assert_eq!((&tcp["listen_port"], udp["override_address"] == tcp["override_address"]), (&json!(8901), true));
    let rules = &config["route"]["rules"];
    assert_eq!((&rules[0]["inbound"][0], &rules[1]["inbound"][0]), (&tcp["tag"], &udp["tag"]));
    assert_eq!((&rules[0]["outbound"], &rules[1]["outbound"]), (&json!("TV"), &json!("TV")));
    assert_eq!(explain("inbound=port-7901-udp => route(TV)"), "代理端口 7901");
}

#[test]
fn asks_for_a_password() {
    let mut t = template();
    let login = Login::new("me", "secret", None).unwrap();
    save(&mut t, None, &Port { login: login.clone(), ..port(7901, "TV") }).unwrap();
    save(&mut t, None, &port(7902, "TV")).unwrap();
    assert_eq!(list(&t)[0].login, login);
    let config = build(&t, &[], &[]).unwrap().config;
    let inbounds = config["inbounds"].as_array().unwrap();
    assert_eq!(inbounds[1]["users"], json!([{ "username": "me", "password": "secret" }]));
    assert!(inbounds[2].get("users").is_none());
}

#[test]
fn makes_room_for_a_limit() {
    let mut t = template();
    let limited = |down: f64| Port { limit: Limit { down, up: 0.0 }, ..port(7901, "TV") };
    assert!(save(&mut t, None, &limited(0.01)).is_err() && save(&mut t, None, &limited(-1.0)).is_err());
    save(&mut t, None, &limited(8.0)).unwrap();
    save(&mut t, None, &port(7902, "TV")).unwrap();
    assert_eq!(list(&t)[0].limit.bytes().down, 1_000_000);
    let kept = t.clone();
    step_back(&mut t, |port| Ok(port + 1000)).unwrap();
    let config = build(&t, &[], &[]).unwrap().config;
    let listens = |i: usize| config["inbounds"][i]["listen_port"].as_u64().unwrap();
    // The rules know it by the number the user gave it.
    assert_eq!((listens(1), listens(2), &config["inbounds"][1]["tag"]), (8901, 7902, &json!("port-7901")));
    // Where the kernel listens is for one run only.
    let read = list(&t)[0].clone();
    save(&mut t, Some(7901), &read).unwrap();
    assert_eq!(t, kept);
}

#[test]
fn follows_new_names() {
    let mut t = template();
    save(&mut t, None, &port(7901, "TV")).unwrap();
    save(&mut t, None, &port(7902, "A / n")).unwrap();
    assert!(groups::remove(&mut t, "TV").unwrap_err().to_string().contains("端口 7901"));
    let mut tv = groups::list(&t).pop().unwrap();
    tv.name = "电视".into();
    groups::save(&mut t, Some("TV"), &tv).unwrap();
    assert!(groups::rename_subscription(&mut t, "A", "B"));
    let ways: Vec<String> = list(&t).into_iter().map(|p| p.outbound).collect();
    assert_eq!(ways, ["电视", "B / n"]);
}

#[test]
fn finds_names_before_its_own_rules() {
    let steps = |kind: &str, value: &str| {
        let mut t = template();
        let own = vec![make(&t, kind, value, "REJECT").unwrap()];
        save(&mut t, None, &Port { rules: own, ..port(7901, "TV") }).unwrap();
        build(&t, &[], &[]).unwrap().config["route"]["rules"].as_array().unwrap().clone()
    };
    let sniff = json!({ "inbound": ["port-7901"], "action": "sniff" });
    assert_eq!(steps("domain_suffix", "ads.example")[0], sniff);
    assert_ne!(steps("port", "443")[0], sniff);
}
