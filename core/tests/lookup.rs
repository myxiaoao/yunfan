//! Needs the kernel and a network: `SING_BOX=/path/to/sing-box cargo test -- --ignored`.

use core_lib::delay;
use core_lib::lookup::{Found, find};
use core_lib::process::{Process, new_addresses};
use core_lib::slots::Slots;
use core_lib::subscription::write_private;
use serde_json::json;
use std::net::TcpListener;
use std::path::PathBuf;
use std::time::Duration;

#[test]
#[ignore]
fn the_kernel_tells_the_rule() {
    let binary = PathBuf::from(std::env::var("SING_BOX").expect("SING_BOX"));
    let dir = tempfile::tempdir().unwrap();
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let (api, test) = new_addresses().unwrap();
    let config = json!({
        "log": { "level": "info", "timestamp": true },
        "inbounds": [
            { "type": "mixed", "tag": "mixed", "listen": "127.0.0.1", "listen_port": port },
            { "type": "http", "tag": "test", "listen": "127.0.0.1", "listen_port": test.port,
              "users": [{ "username": delay::user(0), "password": test.password }] },
        ],
        "outbounds": [
            { "type": "direct", "tag": "DIRECT" },
            { "type": "direct", "tag": "OTHER" },
            { "type": "urltest", "tag": "AUTO", "outbounds": ["DIRECT", "OTHER"], "url": "http://connect.rom.miui.com/generate_204" },
        ],
        "route": { "final": "AUTO", "rules": [
            { "action": "sniff" },
            { "domain_suffix": ["blocked.example"], "action": "reject" },
            { "ip_cidr": ["127.0.0.0/8"], "action": "route", "outbound": "OTHER" },
        ] },
        "experimental": { "clash_api": { "external_controller": format!("127.0.0.1:{}", api.port), "secret": api.secret } },
    });
    let path = dir.path().join("config.json");
    write_private(&path, config.to_string().as_bytes()).unwrap();
    let mut process = Process::spawn(&binary, &path, dir.path(), None).unwrap();
    while !api.is_ready() {
        assert_eq!(process.exited(), None);
        std::thread::sleep(Duration::from_millis(50));
    }

    let ask = |text: &str| find(&api, &config, &Slots::default(), port, text).unwrap();
    let found = |condition: &str, target: &str| Found { condition: condition.into(), target: target.into() };
    assert_eq!(ask("https://a.blocked.example/x"), found("域名 blocked.example", "REJECT"));
    assert_eq!(ask("127.0.0.1"), found("IP 127.0.0.0/8", "OTHER"));
    assert_eq!(ask("www.baidu.com"), found("其他流量", "AUTO"));
    api.retest("AUTO").unwrap();
    assert!(delay::is_online(&test, 0));
    // The relays of Tailscale answer where the network does.
    let nearest = core_lib::derp::nearest(&test, 0);
    assert!(nearest.is_some_and(|region| region > 0), "{nearest:?}");
    assert_eq!(core_lib::derp::nearest(&test, 7), None);
    println!("nearest {nearest:?}");
}
