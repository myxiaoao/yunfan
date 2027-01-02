use core_lib::api::Api;
use core_lib::backup::Backup;
use core_lib::delay::TestEntry;
use core_lib::devices::{self, Device};
use core_lib::draft::{Facts, Tun, draft};
use core_lib::groups::{self, Choice, Group, Nodes, Place, Places};
use core_lib::lan::{Login, Share};
use core_lib::networks::{self, Network};
use core_lib::ports::{self, Limit, Port};
use core_lib::slots::Slots;
use core_lib::subscription::{Store, Subscription};
use core_lib::tailscale::{Guest, Only, Tailnet, lets_in};
use core_lib::{names, rule_groups, rule_sets, rules};
use serde_json::{Value, json};
use std::net::{IpAddr, Ipv4Addr};
use std::path::Path;

const NOW: u64 = 1_000;
const TAILNET: Tailnet = Tailnet {
    server: "",
    routes: true,
    ports: &[],
    only: &Only::new(),
    networks: &[],
    is_exit: false,
    own: &[IpAddr::V4(Ipv4Addr::new(192, 0, 2, 5))],
    direct_port: None,
    port: 3,
    takes_relay_way: false,
};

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
    let device = Device { key: "192.0.2.9".into(), name: "TV".into(), outbound: "Japan".into(), ..Device::default() };
    devices::save(&mut t, &device).unwrap();
    let (router, mode) = ("office".to_owned(), "global".to_owned());
    networks::save(&mut t, &Network { router, name: "Office".into(), mode, outbound: String::new() }).unwrap();
    names::write(&mut t, "nas.example 192.0.2.10").unwrap();
    core_lib::tailscale::set_relay(&mut t, "PROXY", Some(20)).unwrap();
    t
}

/// The config, all rules with those in files, and what the app is told, for these facts.
fn config(tun: Option<Tun>, share: Share) -> (Value, String, Vec<Port>) {
    drafted(template(), tun, share)
}

fn drafted(template: Value, tun: Option<Tun>, share: Share) -> (Value, String, Vec<Port>) {
    with_tailnet(template, tun, share, None)
}

fn with_tailnet(
    template: Value,
    tun: Option<Tun>,
    share: Share,
    tailnet: Option<Tailnet>,
) -> (Value, String, Vec<Port>) {
    let dir = Path::new("/nowhere");
    let places = Places::from([("A / JP".to_owned(), Place { country: "JP".into(), services: vec![] })]);
    let login = Login { user: "u".into(), password: "p".into() };
    let facts = Facts {
        dir,
        now: NOW,
        tun,
        share,
        login: Some(&login),
        tailnet,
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
    let tun = Some(Tun { block_ipv6: true, router: None });
    let (config, ..) = with_tailnet(template(), tun, Share::Gateway, Some(TAILNET));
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
        "tailscale",
        "rule_groups",
        "paused_groups",
        "tailscale_relay",
    ];
    let left: Vec<&String> = found.iter().filter(|key| own.contains(&key.as_str())).collect();
    assert!(left.is_empty(), "the kernel does not start with {left:?}");
    // What the template has of them, or this would say nothing.
    let mut before = vec![];
    keys(&template(), &mut before);
    for key in own.iter().filter(|key| !["from", "lan", "tailscale"].contains(key)) {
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
fn a_plain_rule_closes_no_connection() {
    let dir = tempfile::tempdir().unwrap();
    let (api, test, places) =
        (Api { port: 1, secret: "s".into() }, TestEntry { port: 2, password: "p".into() }, Places::new());
    let networks = ["10.9.0.0/16".to_owned()];
    // Each brings rules of its own into the config, which are none of the user's.
    let through = Tailnet { is_exit: true, networks: &networks, ..TAILNET };
    let all = [
        (false, Share::Off, None),
        (true, Share::Off, None),
        (false, Share::Proxy, None),
        (true, Share::Gateway, None),
        (true, Share::Off, Some(TAILNET)),
        (true, Share::Proxy, Some(Tailnet { networks: &networks, ..TAILNET })),
        (true, Share::Gateway, Some(through)),
    ];
    for (has_tun, share, tailnet) in all {
        let make = |template: &Value, running: Option<&Slots>| {
            let facts = Facts {
                dir: dir.path(),
                now: NOW,
                tun: has_tun.then(|| Tun { block_ipv6: true, router: Some(Ipv4Addr::new(192, 0, 2, 1).into()) }),
                share,
                login: None,
                tailnet,
                addresses: &[Ipv4Addr::new(192, 0, 2, 5)],
                places: &places,
                api: &api,
                test: &test,
                running,
            };
            let draft = draft(template.clone(), &facts, Ok).unwrap();
            (draft.render(&subscriptions(), &[]).unwrap().0.config, draft.slots)
        };
        let mut t = template();
        let (config, slots) = make(&t, None);
        // New files would have a name after the moment.
        std::thread::sleep(std::time::Duration::from_millis(5));
        let is_same = |t: &Value| make(t, Some(&slots)).0 == config;
        assert!(is_same(&t), "{share:?}");
        rules::add(&mut t, "domain", "more.example", "DIRECT", "", "").unwrap();
        rule_sets::edit(&mut t, "mine", "+.d.example\n+.e.example").unwrap();
        assert!(is_same(&t), "{share:?}");
        // Other names need another config.
        names::write(&mut t, "nas.example 192.0.2.11").unwrap();
        assert!(!is_same(&t), "{share:?}");
    }
}

#[test]
fn a_backup_may_hold_all_that_the_user_can_put_in() {
    // Whoever changes to another Mac would hear only there that their own backup is refused.
    let backup = Backup { template: template(), subscriptions: subscriptions(), settings: None };
    assert_eq!(backup.stranger(), None);
}

#[test]
fn keeps_devices_out_of_this_mac() {
    let (with, ..) = config(Some(Tun::default()), Share::Gateway);
    let rules = with["route"]["rules"].as_array().unwrap();
    let is_guard = |r: &&Value| r["rules"][0]["inbound"][0] == "lan-192.0.2.5" && r["action"] == "reject";
    let refuses = |r: &&Value| is_guard(r) && r.to_string().contains("127.0.0.0/8");
    // What this Mac asks through its own TUN is no device's.
    let refusal = rules.iter().find(refuses).unwrap();
    // However they write it: the kernel takes `::ffff:127.0.0.1` and `::1%lo0` for other addresses.
    let written = refusal.to_string();
    assert!(written.contains("::ffff:0:0/96") && written.contains(r#"{"ip_version":6}"#), "{written}");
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

#[test]
fn leads_to_the_tailnet_and_lets_nothing_in() {
    let tun = || Some(Tun { block_ipv6: true, router: None });
    let make = |tun, share| with_tailnet(template(), tun, share, Some(TAILNET)).0;
    for (share, tun) in [(Share::Off, tun()), (Share::Gateway, tun()), (Share::Proxy, None)] {
        let config = make(tun, share);
        let rules = config["route"]["rules"].as_array().unwrap();
        let at = |what: &dyn Fn(&Value) -> bool| rules.iter().position(what);
        let way = at(&|r| r["preferred_by"][0] == "TAILSCALE").unwrap();
        // None of its devices gets to what listens to this Mac only.
        let guard = at(&|r| r["inbound"][0] == "TAILSCALE").unwrap();
        let open = at(&|r| r["rules"][0]["inbound"][0] == "TAILSCALE").unwrap();
        assert_eq!((open + 1, &rules[open]["outbound"]), (guard, &json!("DIRECT")));
        assert_eq!((&rules[guard]["action"], &rules[way]["outbound"]), (&json!("reject"), &json!("TAILSCALE")));
        // The usual rules send its addresses out directly, in each mode, and IPv6 is refused.
        let others = [
            at(&|r| r["clash_mode"] == "direct" || r["rules"][0]["clash_mode"] == "direct"),
            at(&|r| r["no_drop"] == true),
            at(&|r| r["outbound"] == "DIRECT" && r["ip_cidr"].to_string().contains("100.64.0.0/10")),
        ];
        assert!(guard < way && others.into_iter().flatten().all(|other| way < other), "{share:?}");
        // Until it is connected, what is for it goes nowhere.
        assert_eq!(rules[way + 1]["ip_cidr"], json!(["100.64.0.0/10", "fd7a:115c:a1e0::/48"]));
        assert_eq!(rules[way + 1]["action"], "reject");
        // A port that leads one way leads nowhere else.
        let port = at(&|r| r["inbound"][0].as_str().is_some_and(|i| i.starts_with("port-"))).unwrap();
        assert!(port < way);
        // Whoever may use the proxy is not in the network by that.
        let guests = at(&|r| r["action"] == "reject" && r["rules"].to_string().contains("preferred_by"));
        assert_eq!(guests.is_some(), share != Share::Off);
        assert!(guests.is_none_or(|guests| guests < way));
        assert_eq!(config["endpoints"][0]["state_directory"], "tailscale/tailscale");
        assert_eq!(core_lib::tailscale::port(&config), Some(3));
        // The names of the user count more than those of the network, and these more than false addresses.
        let dns = config["dns"]["rules"].as_array().unwrap();
        let first = |what: &str| dns.iter().position(|r| r.to_string().contains(what)).unwrap();
        assert!(first("nas.example") < first("preferred_by") && first("preferred_by") < first("HTTPS"));
    }
    // The ports that are open are in a file, so the kernel stays as it is when they change. Those of the app, which
    // may be others by now, never are.
    let open = |ports| with_tailnet(template(), tun(), Share::Off, Some(Tailnet { ports, ..TAILNET }));
    let ((none, before, _), (some, after, _)) = (open(&[]), open(&[5900, 7890, 7901]));
    let sets = |config: &Value| config["route"]["rule_set"].to_string().matches("TAILSCALE ports").count();
    assert_eq!((sets(&none), sets(&some)), (1, 1));
    assert_eq!(some["route"]["rules"].to_string().matches("5900").count(), 0);
    assert!(!before.contains("5900") && after.contains("5900"));
    let in_file = after.split("set-").find(|s| s.contains("5900")).unwrap();
    assert!(!in_file.contains("7890") && !in_file.contains("7901"), "{in_file}");
    // A router can only pass on a port that stays.
    assert!(none["endpoints"][0].get("listen_port").is_none());
    let fixed = Tailnet { direct_port: Some(41641), ..TAILNET };
    let config = with_tailnet(template(), tun(), Share::Off, Some(fixed)).0;
    assert_eq!(config["endpoints"][0]["listen_port"], 41641);
    // Another server has keys of its own.
    let own = Tailnet { server: "https://hs.example", ..TAILNET };
    let config = with_tailnet(template(), None, Share::Off, Some(own)).0;
    assert_eq!(config["endpoints"][0]["control_url"], "https://hs.example");
    assert_ne!(config["endpoints"][0]["state_directory"], "tailscale/tailscale");
    let without = drafted(template(), tun(), Share::Gateway).0;
    assert!(without.get("endpoints").is_none() && !without.to_string().contains("TAILSCALE"));
}

#[test]
fn leads_to_the_relays_of_the_tailnet_one_way() {
    let make = |t: Value, tailnet| with_tailnet(t, None, Share::Off, tailnet).0;
    let way = |config: &Value| {
        let rules = config["route"]["rules"].as_array().unwrap().iter();
        let of = |r: &&Value| r["auth_user"][0] == "relay";
        let way = rules.filter(of).map(|r| r["outbound"].as_str().unwrap().to_owned()).next();
        assert_eq!(way.is_some(), core_lib::config::has_relay_way(config.to_string().as_bytes()));
        way
    };
    assert_eq!(way(&make(template(), Some(TAILNET))).as_deref(), Some("PROXY"));
    // There are none without the network.
    assert_eq!(way(&make(template(), None)), None);
    // It follows the name of the group, which cannot go meanwhile.
    let mut t = template();
    core_lib::tailscale::set_relay(&mut t, "Japan", Some(20)).unwrap();
    let japan = groups::list(&t).into_iter().find(|g| g.name == "Japan").unwrap();
    assert!(groups::remove(&mut t, "Japan").is_err());
    groups::save(&mut t, Some("Japan"), &Group { name: "Tokyo".into(), ..japan }).unwrap();
    assert_eq!(way(&make(t.clone(), Some(TAILNET))).as_deref(), Some("Tokyo"));
    // A node that is gone leaves the direct way: whoever is far away could not come back to choose another.
    core_lib::tailscale::set_relay(&mut t, "A / gone", Some(20)).unwrap();
    assert_eq!(way(&make(t.clone(), Some(TAILNET))), None);
    core_lib::tailscale::set_relay(&mut t, "A / HK", Some(20)).unwrap();
    assert_eq!(way(&make(t.clone(), Some(TAILNET))).as_deref(), Some("A / HK"));
    assert!(core_lib::tailscale::set_relay(&mut t, "REJECT", Some(20)).is_err());
    core_lib::tailscale::set_relay(&mut t, "", Some(20)).unwrap();
    assert!(t.get("tailscale_relay").is_none() && way(&make(t.clone(), Some(TAILNET))).is_none());
    // A later kernel has it in its config, and is not told of it as it starts.
    let later = |t: &Value| {
        let config = make(t.clone(), Some(Tailnet { takes_relay_way: true, ..TAILNET }));
        assert_eq!(way(&config), None);
        let endpoint = &config["endpoints"][0];
        (endpoint["derp_dialer"]["detour"].as_str().map(str::to_owned), endpoint["derp_region"].as_u64())
    };
    assert_eq!(later(&t), (None, None));
    core_lib::tailscale::set_relay(&mut t, "A / HK", Some(20)).unwrap();
    assert_eq!(later(&t), (Some("A / HK".into()), Some(20)));
    core_lib::tailscale::set_relay(&mut t, "A / gone", Some(20)).unwrap();
    assert_eq!(later(&t), (None, None));
    // It would not start with a way that has no region.
    core_lib::tailscale::set_relay(&mut t, "A / HK", None).unwrap();
    assert_eq!(later(&t), (None, None));
    let takes = core_lib::tailscale::takes_relay_way;
    assert!(takes("1.15.0-beta.8") && takes("1.15.0") && takes("1.16.2") && !takes("1.14.13") && !takes(""));
}

#[test]
fn opens_a_port_to_some_devices() {
    let guest = |last: u8| Guest { name: "phone".into(), addresses: vec![Ipv4Addr::new(100, 64, 0, last).into()] };
    let only = Only::from([(22, vec![guest(2), guest(3)]), (5901, vec![]), (7000, vec![guest(4)])]);
    let ports = [22, 5900, 5901];
    let tailnet = Tailnet { ports: &ports, only: &only, ..TAILNET };
    let (_, files, _) = with_tailnet(template(), None, Share::Off, Some(tailnet));
    let open = r#"[Object {"port": Array [Number(5900)]}, Object {"port": Array [Number(22)], "source_ip_cidr": Array [String("100.64.0.2"), String("100.64.0.3")]}]"#;
    // One that is for nobody is not for all, and one that is closed is for none.
    assert!(files.contains(open) && !files.contains("5901") && !files.contains("7000"), "{files}");
    let lets_in = |port, last| lets_in(&ports, &only, port, Ipv4Addr::new(100, 64, 0, last).into());
    assert!(lets_in(22, 3) && lets_in(5900, 9));
    assert!(!lets_in(22, 9) && !lets_in(5901, 2) && !lets_in(7000, 4));
}

#[test]
fn keeps_the_tailnet_out_of_this_mac_on_the_way_through() {
    let networks = ["192.0.2.0/24".to_owned()];
    let make = |networks, is_exit, share| {
        let tun = Some(Tun { block_ipv6: true, router: None });
        with_tailnet(template(), tun, share, Some(Tailnet { networks, is_exit, ..TAILNET }))
    };
    let of = |config: &Value| -> Vec<Value> {
        let is_from = |r: &&Value| r["inbound"][0] == "TAILSCALE" || r["rules"][0]["inbound"][0] == "TAILSCALE";
        config["route"]["rules"].as_array().unwrap().iter().filter(is_from).cloned().collect()
    };
    let own = json!({ "inbound": ["TAILSCALE"], "rule_set": ["TAILSCALE own"], "action": "reject" });
    let refused = json!({ "inbound": ["TAILSCALE"], "action": "reject" });
    let asks = |config: &Value| {
        let refuses = |r: &Value| r["inbound"][0] == "TAILSCALE" && r["action"] == "reject";
        !config["dns"]["rules"].as_array().unwrap().iter().any(refuses)
    };
    // Nothing goes through as long as the user does not say so.
    let config = make(&[], false, Share::Off).0;
    assert_eq!((of(&config).len(), &of(&config)[1], asks(&config)), (2, &refused, false));
    // To a network around this Mac, but not to this Mac by its address there: that goes past the open ports.
    let (config, files, _) = make(&networks, false, Share::Off);
    let rules = of(&config);
    assert_eq!((&rules[1], &rules[3], rules.len(), asks(&config)), (&own, &refused, 4, false));
    assert_eq!((&rules[2]["ip_cidr"], &rules[2]["outbound"]), (&json!(networks), &json!("DIRECT")));
    assert_eq!(config["endpoints"][0]["advertise_routes"], json!(networks));
    assert!(["127.0.0.0/8", "192.0.2.5", "198.18.0.1/30"].iter().all(|own| files.contains(own)));
    // To the internet by the rules of the user, for which they ask for names here.
    for share in [Share::Off, Share::Gateway] {
        let (config, ..) = make(&networks, true, share);
        let rules = of(&config);
        assert_eq!((&rules[1], asks(&config)), (&own, true));
        assert_eq!((&rules[3]["preferred_by"][0], &rules[3]["action"]), (&json!("TAILSCALE"), &json!("reject")));
        // Nothing private but what is shared, also not by a name: whatever goes directly was looked up right before.
        let hides = |r: &Value| r["action"] == "reject" && r.to_string().contains("ip_is_private");
        assert!(hides(&rules[4]) && rules[4].to_string().contains(r#""invert":true"#));
        // One address beyond is enough, whatever else a name leads to.
        assert!(rules[4].to_string().contains(r#""10.0.0.0/8","172.16.0.0/12""#));
        let all = config["route"]["rules"].as_array().unwrap();
        let mut from = all.iter().skip_while(|r| !hides(r));
        let mut guarded = false;
        for rule in from.by_ref() {
            let leads_out = rule["outbound"] == "DIRECT" && rule["rules"][0].get("ip_version").is_none();
            assert!(!leads_out || guarded, "{rule}");
            // What the local network is kept from stands between.
            guarded = hides(rule) || (guarded && (leads_out || rule["rules"][0]["inbound"][0] != "TAILSCALE"));
        }
        assert!(!all.contains(&refused));
    }
    // With all of them shared there is nothing left to refuse by its address, which without one would be everything.
    let all = ["10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16", "fc00::/7"].map(str::to_owned);
    assert!(!make(&all, true, Share::Off).0.to_string().contains(r#""ip_cidr":[]"#));
}

#[test]
fn sends_a_device_of_the_tailnet_one_way() {
    let mut t = template();
    let phone = Device { key: "100.64.0.3".into(), also: vec!["fd7a:115c:a1e0::3".into()], ..Device::default() };
    devices::save(&mut t, &Device { outbound: "DIRECT".into(), ..phone.clone() }).unwrap();
    let make =
        |is_exit, share| with_tailnet(t.clone(), Some(Tun::default()), share, Some(Tailnet { is_exit, ..TAILNET })).0;
    let at = |config: &Value, what: &dyn Fn(&Value) -> bool| {
        config["route"]["rules"].as_array().unwrap().iter().position(what)
    };
    let is_own = |r: &Value| r["rules"][0]["source_ip_cidr"] == json!(["100.64.0.3/32", "fd7a:115c:a1e0::3/128"]);
    // Only what goes through this Mac has a way to choose, whoever else may use it.
    assert!(at(&make(false, Share::Gateway), &is_own).is_none());
    for share in [Share::Off, Share::Gateway] {
        let config = make(true, share);
        let rules = config["route"]["rules"].as_array().unwrap();
        let last = rules.iter().rposition(is_own).unwrap();
        assert_eq!(rules[last]["outbound"], "DIRECT");
        // What it must not reach is refused before, also by a name that was looked up.
        let refuses = |r: &Value| r["rules"][0]["inbound"][0] == "TAILSCALE" && r["action"] == "reject";
        let looks_up = |r: &Value| r["rules"][0]["inbound"][0] == "TAILSCALE" && r["action"] == "resolve";
        let guard = rules[..last].iter().rposition(refuses).unwrap();
        // What stands between is for the devices of the local network.
        let is_others = |r: &Value| r["rules"][0]["inbound"][0] == "lan-192.0.2.5";
        assert!(looks_up(&rules[guard - 1]) && rules[guard + 1..last].iter().all(is_others));
        // The modes and the rules of the user come later, and the other device keeps its way.
        let modes = at(&config, &|r| r["clash_mode"] == "direct" || r["rules"][0]["clash_mode"] == "direct");
        assert!(modes.is_none_or(|modes| last < modes));
        assert!(last < at(&config, &|r| r["outbound"] == "Japan" && !is_own(r)).unwrap());
        let other = at(&config, &|r| r["rules"][0]["source_ip_cidr"] == json!(["192.0.2.9/32"]));
        assert_eq!(other.is_some(), share == Share::Gateway);
    }
}

#[test]
fn leads_names_of_the_user_to_the_tailnet() {
    let mut t = template();
    names::write(&mut t, "nas.example 100.64.0.2").unwrap();
    for (is_exit, share) in [(false, Share::Off), (true, Share::Off), (true, Share::Gateway)] {
        let config = with_tailnet(t.clone(), None, share, Some(Tailnet { is_exit, ..TAILNET })).0;
        let rules = config["route"]["rules"].as_array().unwrap();
        let step =
            rules.iter().position(|r| r["action"] == "resolve" && r.to_string().contains("nas.example")).unwrap();
        // Only then it is known that it leads there, and the usual rules would send it out directly.
        let way = step + rules[step..].iter().position(|r| r["preferred_by"][0] == "TAILSCALE").unwrap();
        assert_eq!((&rules[way]["outbound"], &rules[way + 1]["action"]), (&json!("TAILSCALE"), &json!("reject")));
        // Whoever is kept out does not get in by the name.
        let kept_out = &rules[step + 1..way];
        assert!(kept_out.iter().all(|r| r["action"] == "reject" && r.to_string().contains("preferred_by")));
        assert_eq!(kept_out.len(), usize::from(is_exit) + usize::from(share != Share::Off));
    }
}

#[test]
fn wants_its_name_for_itself() {
    let mut t = template();
    t["outbounds"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "type": "selector", "tag": "TAILSCALE", "outbounds": ["DIRECT"] }));
    let facts = |t: &Value| core_lib::config::build(t, &subscriptions(), &[]).map(drop);
    assert!(facts(&t).is_ok());
    t["tailscale"] = json!({ "server": "", "port": 1 });
    assert!(facts(&t).unwrap_err().to_string().contains("TAILSCALE"));
}

#[test]
fn says_in_words_what_the_tailnet_takes() {
    assert_eq!(rules::explain("preferred_by=TAILSCALE => route(TAILSCALE)"), "Tailscale 网络");
    let said = "(inbound=TAILSCALE && ip_cidr=[127.0.0.1/32 ::1/128] && rule_set=TAILSCALE ports) => route(DIRECT)";
    assert!(core_lib::tailscale::is_let_in(said) && !core_lib::tailscale::is_let_in("inbound=TAILSCALE => reject()"));
    assert_eq!(rules::explain(said), "来自 Tailscale 的连接");
    assert_eq!(rules::describe(&json!({ "inbound": ["TAILSCALE"], "action": "reject" })), "来自 Tailscale 的连接");
}
