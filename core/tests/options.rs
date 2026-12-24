use core_lib::options::{self, read, write};
use serde_json::{Value, json};

fn template() -> Value {
    json!({
        "dns": {
            "servers": [
                { "type": "https", "tag": "cn", "server": "223.5.5.5" },
                { "type": "https", "tag": "remote", "server": "1.1.1.1", "detour": "NODE" },
                { "type": "fakeip", "tag": "fake" },
            ],
            "rules": [
                { "domain_suffix": ["test"], "server": "local" },
                { "domain": ["a.example"], "domain_suffix": ["lan"], "domain_regex": [r"^time\..*\.com$"], "server": "cn" },
                { "query_type": ["A"], "server": "fake" },
                { "rule_set": ["cn"], "server": "cn" },
            ],
            "final": "remote",
        },
        "inbounds": [{ "type": "tun", "stack": "mixed", "mtu": 1500, "strict_route": true, "route_exclude_address": ["10.0.0.0/8"] }],
        "route": { "default_domain_resolver": "cn", "rules": [{ "action": "sniff" }, { "port": [53], "action": "hijack-dns" }] },
    })
}

#[test]
fn writing_what_was_read_changes_nothing() {
    let mut t = template();
    let options = read(&t).unwrap();
    assert_eq!(options.direct_dns, "https://223.5.5.5/dns-query");
    assert_eq!(options.real_ip, ["a.example", "+.lan", "time.*.com"]);
    write(&mut t, &options).unwrap();
    assert_eq!(t, template());
}

#[test]
fn writes_each_option() {
    let mut t = template();
    let mut options = read(&t).unwrap();
    options.direct_dns = "119.29.29.29".into();
    options.proxy_dns = Some("tls://8.8.8.8:853".into());
    options.real_ip = vec!["+.local".into(), " ".into()];
    options.sniff = false;
    let tun = options.tun.as_mut().unwrap();
    (tun.stack, tun.mtu, tun.strict_route) = ("system".into(), 9000, false);
    tun.exclude.clear();
    write(&mut t, &options).unwrap();

    assert_eq!(t["dns"]["servers"][0], json!({ "type": "udp", "tag": "cn", "server": "119.29.29.29" }));
    assert_eq!(t["dns"]["servers"][1]["server_port"], 853);
    assert_eq!(t["dns"]["servers"][1]["detour"], "NODE");
    assert_eq!(t["dns"]["rules"][1], json!({ "domain_suffix": ["local"], "server": "cn" }));
    assert_eq!(t["route"]["rules"].as_array().unwrap().len(), 1);
    assert_eq!(t["inbounds"][0]["mtu"], 9000);

    options.real_ip.clear();
    options.sniff = true;
    write(&mut t, &options).unwrap();
    assert_eq!(t["dns"]["rules"].as_array().unwrap().len(), 3);
    assert_eq!(t["route"]["rules"][0], json!({ "action": "sniff" }));
    options.real_ip = vec!["b.example".into()];
    write(&mut t, &options).unwrap();
    assert_eq!(t["dns"]["rules"][1], json!({ "domain": ["b.example"], "server": "cn" }));
}

#[test]
fn refuses_bad_values() {
    let refused = |change: fn(&mut core_lib::options::Options)| {
        let mut t = template();
        let mut options = read(&t).unwrap();
        change(&mut options);
        write(&mut t, &options).is_err()
    };
    assert!(refused(|o| o.direct_dns = "https://dns.example/dns-query".into()));
    assert!(refused(|o| o.direct_dns = "ftp://1.1.1.1".into()));
    assert!(refused(|o| o.direct_dns = String::new()));
    assert!(refused(|o| o.tun.as_mut().unwrap().mtu = 10));
    assert!(refused(|o| o.tun.as_mut().unwrap().stack = "x".into()));
}

#[test]
fn changes_the_port_and_the_delay_test() {
    let mut t = json!({
        "inbounds": [{ "type": "tun" }, { "type": "mixed", "listen_port": 7890 }],
        "outbounds": [{ "type": "selector" }, { "type": "urltest", "interval": "1h30m" }, { "type": "urltest" }],
    });
    assert_eq!(options::port(&t), Some(7890));
    assert!(options::set_port(&mut t, 80).is_err());
    options::set_port(&mut t, 7891).unwrap();
    assert_eq!(options::port(&t), Some(7891));

    let mut test = options::read_test(&t);
    assert_eq!((test.interval, test.tolerance), (5400, 50));
    assert!(options::write_test(&mut t, &test).is_err());
    test.interval = 600;
    test.url = "t.example".into();
    assert!(options::write_test(&mut t, &test).is_err());
    test.url = "https://t.example".into();
    options::write_test(&mut t, &test).unwrap();
    assert_eq!(t["outbounds"][0].get("url"), None);
    assert_eq!(t["outbounds"][2]["interval"], "600s");
    assert_eq!(options::read_test(&t), test);
}
