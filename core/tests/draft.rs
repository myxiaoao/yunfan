use core_lib::api::Api;
use core_lib::delay::TestEntry;
use core_lib::devices::{self, Device};
use core_lib::draft::{Facts, Tun, draft};
use core_lib::groups::{self, Choice, Group, Nodes, Place, Places};
use core_lib::lan::{Login, Share};
use core_lib::networks::{self, Network};
use core_lib::ports::{self, Limit, Port};
use core_lib::subscription::{Store, Subscription};
use core_lib::{names, rule_groups, rule_sets, rules};
use serde_json::{Value, json};
use std::net::Ipv4Addr;
use std::path::Path;

const NOW: u64 = 1_000;

fn subscriptions() -> Vec<Subscription> {
    let mut store = Store::default();
    store.add_manual("A", "trojan://p@a.example:443#HK\ntrojan://p@b.example:443#JP").unwrap();
    store.subscriptions
}

/// The one that comes with the app, with something of all that the user can put in.
fn template() -> Value {
    let mut t: Value = serde_json::from_str(include_str!("../../app/ext/app-native/src/template.json")).unwrap();
    let nodes = Some(Nodes { countries: vec!["JP".into()], ..Nodes::default() });
    let japan = Group { name: "Japan".into(), choice: Choice::User, members: vec![], nodes, locked: true };
    groups::save(&mut t, None, &japan).unwrap();
    rules::add(&mut t, "domain", "paused.example", "Japan", "a note", "Paused").unwrap();
    rule_groups::set_on(&mut t, "Paused", false).unwrap();
    rules::add(&mut t, "domain", "japan.example", "Japan", "a note", "Work").unwrap();
    rules::add_until(&mut t, "domain", "ended.example", "Japan", "", NOW - 1).unwrap();
    rules::add_until(&mut t, "domain", "later.example", "Japan", "", NOW + 9).unwrap();
    rule_sets::add_own(&mut t, "mine", "# mine\n+.d.example").unwrap();
    rules::add(&mut t, "rule_set", "mine", "REJECT", "", "").unwrap();
    let limit = Limit { down: 8.0, up: 0.0 };
    let (outbound, note) = ("PROXY".to_owned(), "a note".to_owned());
    let port = Port { port: 7901, outbound, rules: vec![], note, login: None, limit, to: None, inner: None };
    ports::save(&mut t, None, &port).unwrap();
    let device = Device { key: "192.0.2.9".into(), name: "TV".into(), outbound: "Japan".into() };
    devices::save(&mut t, &device).unwrap();
    let (router, mode) = ("office".to_owned(), "global".to_owned());
    networks::save(&mut t, &Network { router, name: "Office".into(), mode, outbound: String::new() }).unwrap();
    names::write(&mut t, "nas.example 192.0.2.10").unwrap();
    t
}

/// The config, all rules with those in files, and what the app is told, for these facts.
fn config(tun: Option<Tun>, share: Share) -> (Value, String, Vec<Port>) {
    drafted(template(), tun, share)
}

fn drafted(template: Value, tun: Option<Tun>, share: Share) -> (Value, String, Vec<Port>) {
    let dir = Path::new("/nowhere");
    let places = Places::from([("A / JP".to_owned(), Place { country: "JP".into(), services: vec![] })]);
    let login = Login { user: "u".into(), password: "p".into() };
    let facts = Facts {
        dir,
        now: NOW,
        tun,
        share,
        login: Some(&login),
        addresses: &[Ipv4Addr::new(192, 0, 2, 5)],
        places: &places,
        api: &Api { port: 1, secret: "s".into() },
        test: &TestEntry { port: 2, password: "p".into() },
        running: None,
    };
    let draft = draft(template, &facts, |port| Ok(port + 1000)).unwrap();
    // One that ended is taken out of the template at the next look.
    assert_eq!((draft.next_end, draft.global.as_deref()), (Some(NOW - 1), Some("PROXY")));
    let config = draft.render(&subscriptions(), &[]).unwrap().0.config;
    let rules = format!("{}{:?}", config["route"]["rules"], draft.slots);
    (config, rules, draft.ports)
}

fn outbound<'a>(config: &'a Value, tag: &str) -> &'a Value {
    config["outbounds"].as_array().unwrap().iter().find(|o| o["tag"] == tag).unwrap()
}

/// All keys anywhere in a config.
fn keys(value: &Value, all: &mut Vec<String>) {
    match value {
        Value::Object(fields) => fields.iter().for_each(|(key, value)| {
            all.push(key.clone());
            keys(value, all);
        }),
        Value::Array(items) => items.iter().for_each(|item| keys(item, all)),
        _ => {}
    }
}

#[test]
fn leaves_no_key_of_the_app_in_the_config() {
    let (config, ..) = config(Some(Tun { block_ipv6: true, router: None }), Share::Gateway);
    let mut found = vec![];
    keys(&config, &mut found);
    let own = [
        "note",
        "group",
        "until",
        "from",
        "list",
        "text",
        "nodes",
        "locked",
        "ports",
        "devices",
        "networks",
        "names",
        "lan",
        "rule_groups",
        "paused_groups",
    ];
    let left: Vec<&String> = found.iter().filter(|key| own.contains(&key.as_str())).collect();
    assert!(left.is_empty(), "the kernel does not start with {left:?}");
    // What the template has of them, or this would say nothing.
    let mut before = vec![];
    keys(&template(), &mut before);
    for key in own.iter().filter(|key| !["from", "lan"].contains(key)) {
        assert!(before.iter().any(|b| b == key), "{key}");
    }
}

#[test]
fn takes_the_steps_in_their_order() {
    let (config, rules, ports) = config(Some(Tun { block_ipv6: true, router: None }), Share::Gateway);
    // Neither the rules of a paused group nor those that ended, also where a mode leaves out the locked ones.
    assert!(rules.contains("japan.example") && rules.contains("later.example"));
    assert!(!rules.contains("paused.example") && !rules.contains("ended.example"));
    // A group holds the nodes of its country, and nothing that goes directly.
    assert_eq!(outbound(&config, "Japan")["outbounds"], json!(["A / JP"]));
    // The kernel leaves the port with a limit to the app, which knows where it listens instead.
    let inbounds = config["inbounds"].to_string();
    assert!(inbounds.contains("8901") && !inbounds.contains(r#""listen_port":7901"#));
    assert_eq!((ports[0].port, ports[0].inner), (7901, Some(8901)));
    // IPv6 is refused before the program gets any other answer.
    let first = config["route"]["rules"].as_array().unwrap().iter().position(|r| r["action"] == "sniff").unwrap();
    let refused = config["route"]["rules"].as_array().unwrap().iter().position(|r| r["no_drop"] == true).unwrap();
    assert!(refused < first);
}

#[test]
fn takes_what_others_send_on_only_with_a_tun() {
    for (tun, share, has_dns) in
        [(true, Share::Gateway, true), (false, Share::Gateway, false), (true, Share::Proxy, false)]
    {
        let (config, ..) = config(tun.then(Tun::default), share);
        let inbounds = config["inbounds"].to_string();
        assert!(inbounds.contains("192.0.2.5"), "the proxy is there either way");
        assert_eq!(inbounds.contains("lan-dns-"), has_dns, "{tun} {share:?}");
        assert_eq!(inbounds.contains(r#""type":"tun""#), tun);
        // Fake addresses mean nothing without one.
        assert_eq!(config["dns"]["rules"].to_string().contains("fake"), tun);
    }
}

#[test]
fn waits_less_for_names() {
    let with = |key: &str, value: Value| {
        let mut t = template();
        t["dns"][key] = value;
        drafted(t, None, Share::Off).0["dns"].clone()
    };
    let dns = with("strategy", json!("ipv4_only"));
    assert_eq!((&dns["timeout"], &dns["optimistic"]["enabled"]), (&json!("5s"), &json!(true)));
    // What the user wrote stays, and the kernel takes no two that contradict each other.
    assert_eq!(with("timeout", json!("9s"))["timeout"], "9s");
    assert_eq!(with("optimistic", json!(false))["optimistic"], false);
    assert!(with("disable_expire", json!(true)).get("optimistic").is_none());
}

#[test]
fn asks_the_router_only_as_told() {
    let ask = |router: Option<&str>| {
        let router = router.map(|r| r.parse().unwrap());
        config(Some(Tun { block_ipv6: false, router }), Share::Off).0["dns"].to_string().contains("home.arpa")
    };
    assert!(ask(Some("192.0.2.1")) && !ask(None));
}

#[test]
fn leaves_a_config_with_names_alone() {
    let dir = tempfile::tempdir().unwrap();
    let (api, test, places) =
        (Api { port: 1, secret: "s".into() }, TestEntry { port: 2, password: "p".into() }, Places::new());
    let make = |template: Value, running: Option<&Value>| {
        let facts = Facts {
            dir: dir.path(),
            now: NOW,
            tun: Some(Tun::default()),
            share: Share::Off,
            login: None,
            addresses: &[],
            places: &places,
            api: &api,
            test: &test,
            running,
        };
        draft(template, &facts, Ok).unwrap().render(&subscriptions(), &[]).unwrap().0.config
    };
    let running = make(template(), None);
    // New files would have a name after the moment.
    std::thread::sleep(std::time::Duration::from_millis(5));
    assert_eq!(make(template(), Some(&running)), running);
    let mut more = template();
    rules::add(&mut more, "domain", "more.example", "DIRECT", "", "").unwrap();
    assert_eq!(make(more, Some(&running)), running);
    // Other names need another config.
    let mut other = template();
    names::write(&mut other, "nas.example 192.0.2.11").unwrap();
    assert_ne!(make(other, Some(&running)), running);
}

#[test]
fn keeps_devices_out_of_this_mac() {
    let (with, ..) = config(Some(Tun::default()), Share::Gateway);
    let rules = with["route"]["rules"].as_array().unwrap();
    let is_guard = |r: &&Value| r["rules"][0]["inbound"][0] == "lan-192.0.2.5" && r["action"] == "reject";
    let refuses = |r: &&Value| is_guard(r) && r.to_string().contains("127.0.0.0/8");
    // What this Mac asks through its own TUN is no device's.
    let refusal = rules.iter().find(refuses).unwrap();
    assert_eq!(refusal["rules"][1], json!({ "source_ip_cidr": ["198.18.0.1/30"], "invert": true }));
    // Whatever goes directly was looked up and refused right before.
    let mut guarded = false;
    for rule in rules {
        let leads_out = rule["outbound"] == "DIRECT" && rule["inbound"][0].as_str().is_none();
        assert!(!leads_out || guarded, "{rule}");
        guarded = refuses(&rule) || (guarded && leads_out);
    }
    let looks: Vec<&Value> = rules
        .iter()
        .filter(|r| r["action"] == "resolve" && is_guard(&&json!({ "rules": r["rules"], "action": "reject" })))
        .collect();
    // By the server for the rest: the kernel's own rules for names have false addresses.
    assert!(!looks.is_empty() && looks.iter().all(|r| r["server"] == "cn"));
    let (without, ..) = config(Some(Tun::default()), Share::Off);
    assert!(!without["route"]["rules"].to_string().contains("127.0.0.0/8"));
}
