use base64::{Engine, engine::general_purpose::STANDARD};
use core_lib::backup::Backup;
use core_lib::parse::{Node, parse};
use core_lib::subscription::Store;
use serde_json::{Value, json};

fn ok(node: &Node) -> &Value {
    node.outbound.as_ref().unwrap_or_else(|e| panic!("{}: {e}", node.name))
}

#[test]
fn clash_nodes_keep_their_options() {
    let nodes = parse(
        r#"
proxies:
  - {name: any, type: anytls, server: a.example, port: 8443, password: 12345, sni: s.example, client-fingerprint: chrome, skip-cert-verify: false}
  - {name: ws, type: vless, server: 1.2.3.4, port: 443, uuid: u, tls: true, servername: s.example, network: ws, ws-opts: {path: "/p?ed=2048", headers: {Host: h.example}}}
  - {name: hop, type: hysteria2, server: h.example, port: 443, ports: "20000-30000,40000", password: p, up: "30 Mbps", obfs: salamander, obfs-password: o}
  - {name: old, type: ssr, server: h.example, port: 1}
  - {name: x, type: vless, server: h.example, port: 443, uuid: u, network: xhttp}
"#,
    )
    .unwrap();
    assert_eq!(ok(&nodes[0])["password"], "12345");
    assert_eq!(ok(&nodes[0])["tls"]["utls"]["fingerprint"], "chrome");
    assert_eq!(ok(&nodes[0])["tls"].get("insecure"), None);
    let ws = &ok(&nodes[1])["transport"];
    assert_eq!((&ws["path"], &ws["max_early_data"]), (&json!("/p"), &json!(2048)));
    assert_eq!(ws["headers"]["Host"], "h.example");
    let hop = ok(&nodes[2]);
    assert_eq!(hop["server_ports"], json!(["20000:30000", "40000:40000"]));
    assert_eq!(hop["up_mbps"], 30);
    assert_eq!(nodes[3].outbound.as_ref().unwrap_err(), "不支持 ssr 协议");
    assert_eq!(nodes[4].outbound.as_ref().unwrap_err(), "不支持 xhttp 传输");
}

#[test]
fn reads_what_the_kernel_can_do_besides() {
    let nodes = parse(
        r#"
proxies:
  - {name: s5, type: snell, server: a.example, port: 1, psk: p, version: 5, obfs-opts: {mode: http, host: h.example}}
  - {name: s6, type: snell, server: a.example, port: 1, psk: 1.10, version: 6, userkey: u, mode: unshaped}
  - {name: s, type: snell, server: a.example, port: 1, psk: p}
  - {name: t, type: snell, server: a.example, port: 1, psk: p, version: 4, obfs-opts: {mode: tls}}
  - {name: n, type: naive, server: a.example, port: 443, username: u, password: p, udp-over-tcp: true, protocol: quic, alpn: [h3]}
  - {name: h, type: hysteria, server: a.example, port: 443, auth-str: p, up: "30 Mbps", down: 100, ports: 1-9, obfs: o}
  - {name: f, type: hysteria, server: a.example, port: 443, auth-str: p, up: 1, down: 1, protocol: faketcp}
  - {name: st, type: ss, server: a.example, port: 443, cipher: aes-128-gcm, password: p, client-fingerprint: chrome,
     plugin: shadow-tls, plugin-opts: {host: h.example, password: x, version: 3}}
"#,
    )
    .unwrap();
    let why = |i: usize| nodes[i].outbound.clone().unwrap_err();
    assert_eq!((&ok(&nodes[0])["version"], &ok(&nodes[0])["obfs_host"]), (&json!(4), &json!("h.example")));
    assert!(ok(&nodes[0]).get("tls").is_none());
    assert_eq!(ok(&nodes[1])["psk"], "1.10");
    assert_eq!((&ok(&nodes[1])["userkey"], &ok(&nodes[1])["mode"]), (&json!("u"), &json!("unshaped")));
    assert_eq!((why(2), why(3)), ("不支持 Snell v1".into(), "不支持 tls 混淆".into()));
    let naive = ok(&nodes[4]);
    assert_eq!((&naive["quic"], &naive["tls"]), (&json!(true), &json!({ "enabled": true })));
    assert_eq!(naive["udp_over_tcp"], json!({ "enabled": true, "version": 1 }));
    let hysteria = ok(&nodes[5]);
    assert_eq!((&hysteria["up_mbps"], &hysteria["down_mbps"]), (&json!(30), &json!(100)));
    assert_eq!((&hysteria["server_ports"], &hysteria["obfs"]), (&json!(["1:9"]), &json!("o")));
    assert_eq!(why(6), "不支持 faketcp 传输");
    let hull = &ok(&nodes[7])["shadow_tls"];
    assert_eq!((&hull["version"], &hull["tls"]["utls"]["fingerprint"]), (&json!(3), &json!("chrome")));

    let nodes = parse(
        "snell://p%40@a.example:1?version=4&obfs=http&obfs-host=h.example#s\n\
         hysteria://a.example:443?auth=p&peer=s.example&insecure=1&upmbps=10&downmbps=20&obfs=xplus&obfsParam=o#h\n\
         naive+https://u:p%40@a.example#n\n\
         ss://YWVzLTEyOC1nY206cA@a.example:443?plugin=shadow-tls%3Bhost%3Dh.example%3Bversion%3D3%3Bpassword%3Dx#t",
    )
    .unwrap();
    assert_eq!((&ok(&nodes[0])["psk"], &ok(&nodes[0])["obfs_mode"]), (&json!("p@"), &json!("http")));
    let hysteria = ok(&nodes[1]);
    assert_eq!((&hysteria["obfs"], &hysteria["tls"]["insecure"]), (&json!("o"), &json!(true)));
    assert_eq!((&ok(&nodes[2])["password"], &ok(&nodes[2])["server_port"]), (&json!("p@"), &json!(443)));
    let hull = &ok(&nodes[3])["shadow_tls"];
    assert_eq!((&hull["version"], &hull["password"]), (&json!(3), &json!("x")));
}

#[test]
fn unquoted_numbers_stay_as_they_are_written() {
    let nodes = parse(
        r#"
proxies:
  - {name: a, type: trojan, server: a.example, port: 443, password: 10e5}
  - name: block
    type: vless
    server: a.example
    port: 443
    uuid: u
    tls: true
    reality-opts:
      public-key: key
      short-id: 0e123456 # as the provider has it
"#,
    )
    .unwrap();
    assert_eq!(ok(&nodes[0])["password"], "10e5");
    assert_eq!(ok(&nodes[1])["tls"]["reality"]["short_id"], "0e123456");
    // A text that only looks like it is left alone.
    let named =
        parse(r#"proxies: [{name: "password: 1.10, x", type: trojan, server: a.example, port: 1, password: p}]"#);
    assert_eq!(named.unwrap()[0].name, "password: 1.10, x");
}

#[test]
fn fills_in_what_other_clients_do() {
    let nodes = parse(
        r#"
proxies:
  - {name: a, type: vmess, server: 203.0.113.1, port: 443, uuid: u, cipher: auto, tls: true, network: ws, ws-opts: {headers: {host: h.example}}}
  - {name: b, type: vmess, server: 203.0.113.1, port: 80, uuid: u, cipher: auto}
  - {name: c, type: trojan, server: t.example, port: 443, password: p, network: ws, ws-opts: {headers: {Host: h.example}}}
"#,
    )
    .unwrap();
    assert_eq!(
        (&ok(&nodes[0])["security"], &ok(&nodes[0])["tls"]["server_name"]),
        (&json!("aes-128-gcm"), &json!("h.example"))
    );
    assert_eq!(ok(&nodes[1])["security"], "auto");
    assert!(ok(&nodes[2])["tls"].get("server_name").is_none());

    let links = "vless://u@v.example:443?pbk=key&sid=01&flow=xtls-rprx-vision-udp443\n\
                 hy2://p,1:x@h.example:443,20000-30000/?sni=s.example#hop\nhysteria2://p@my-host.example#plain";
    let nodes = parse(links).unwrap();
    let reality = ok(&nodes[0]);
    assert_eq!(
        (&reality["tls"]["reality"]["public_key"], &reality["flow"]),
        (&json!("key"), &json!("xtls-rprx-vision"))
    );
    let hop = ok(&nodes[1]);
    assert_eq!(hop["server_ports"], json!(["443:443", "20000:30000"]));
    assert_eq!((&hop["password"], &hop["tls"]["server_name"]), (&json!("p,1:x"), &json!("s.example")));
    assert_eq!(ok(&nodes[2])["server_port"], 443);
}

#[test]
fn share_links_plain_and_base64() {
    let vmess = STANDARD.encode(
        r#"{"v":"2","ps":"vm","add":"v.example","port":"443","id":"u","aid":"0","scy":"auto","net":"ws","host":"h.example","path":"/w","tls":"tls"}"#,
    );
    let links = format!(
        "vless://u@v.example:443?security=reality&pbk=key&sid=0123&fp=firefox&flow=xtls-rprx-vision&sni=s.example#%E9%A6%99%E6%B8%AF\n\
         ss://{}@s.example:8388#ss\nvmess://{vmess}\nhy2://us:er@[2001:db8::1]:443?insecure=1#hy\nssr://abc\nvless://bad port#broken\n",
        STANDARD.encode("aes-128-gcm:pa:ss")
    );
    for body in [links.clone(), STANDARD.encode(&links)] {
        let nodes = parse(&body).unwrap();
        assert_eq!(nodes.len(), 6);
        assert_eq!(nodes[0].name, "香港");
        assert_eq!(ok(&nodes[0])["tls"]["reality"]["short_id"], "0123");
        assert_eq!(ok(&nodes[1])["password"], "pa:ss");
        assert_eq!(ok(&nodes[2])["tls"]["server_name"], "h.example");
        assert_eq!(ok(&nodes[2])["transport"]["path"], "/w");
        assert_eq!(ok(&nodes[3])["server"], "2001:db8::1");
        assert_eq!(ok(&nodes[3])["password"], "us:er");
        assert!(nodes[4].outbound.is_err());
        assert_eq!((nodes[5].name.as_str(), nodes[5].outbound.is_err()), ("broken", true));
    }
}

#[test]
fn links_of_plain_proxies() {
    let both = STANDARD.encode("me:p@ss");
    let links = format!(
        "socks5://me:p%40ss@a.example:1080#one\nsocks://{both}@b.example:1081\nsocks5://c.example\n\
         http://d.example:80\nhttps://me:pw@e.example#web\nhttps://a.example/status\nhttps://t.example"
    );
    let nodes = parse(&links).unwrap();
    let one = ok(&nodes[0]);
    assert_eq!((&one["type"], &one["server_port"], &one["password"]), (&json!("socks"), &json!(1080), &json!("p@ss")));
    assert_eq!((nodes[1].name.as_str(), &ok(&nodes[1])["username"]), ("b.example", &json!("me")));
    assert!(ok(&nodes[2]).get("username").is_none());
    assert_eq!((&ok(&nodes[3])["type"], &ok(&nodes[3])["server_port"]), (&json!("http"), &json!(80)));
    assert!(ok(&nodes[3]).get("tls").is_none());
    assert_eq!((&ok(&nodes[4])["server_port"], &ok(&nodes[4])["tls"]["enabled"]), (&json!(443), &json!(true)));
    // Addresses of pages are none.
    assert!(nodes[5].outbound.is_err() && nodes[6].outbound.is_err());
}

#[test]
fn singbox_reads_no_file_of_this_mac() {
    let node = |tls: &str| {
        let text = format!(
            r#"{{"outbounds":[{{"type":"trojan","tag":"n","server":"h","server_port":1,"password":"p","tls":{tls}}}]}}"#
        );
        parse(&text).unwrap().remove(0).outbound
    };
    assert!(node(r#"{"enabled":true,"alpn":["h2"]}"#).is_ok());
    for tls in [r#"{"certificate_path":"/etc/x"}"#, r#"{"ech":{"config_path":"x"}}"#, r#"{"x":[{"key_path":"x"}]}"#] {
        assert!(node(tls).unwrap_err().contains("_path"), "{tls}");
    }
}

#[test]
fn singbox_takes_only_proxies() {
    let nodes = parse(
        r#"{"outbounds":[{"type":"direct","tag":"d"},{"type":"tor","tag":"t","executable_path":"/bin/x"},
            {"type":"selector","tag":"s","outbounds":["n"]},{"type":"trojan","tag":"n","server":"h","server_port":1,"password":"p"}]}"#,
    )
    .unwrap();
    let shown: Vec<_> = nodes.iter().map(|n| (n.name.as_str(), n.outbound.clone().err())).collect();
    assert_eq!(shown, [("t", Some("不支持 \"tor\" 协议".into())), ("n", None)]);
}

#[test]
fn singbox_says_which_nodes_are_of_no_use() {
    let nodes = parse(
        r#"{"outbounds":[{"type":"trojan","tag":"a","server":"h","server_port":1,"password":"p","shadow_tls":"x"}],
            "endpoints":[{"type":"wireguard","tag":"w"}]}"#,
    )
    .unwrap();
    let why: Vec<_> = nodes.iter().map(|n| n.outbound.clone().unwrap_err()).collect();
    assert_eq!(why, ["ShadowTLS 的设置无效", "不支持 \"wireguard\" 协议"]);
}

#[test]
fn drops_no_option_in_silence() {
    let node = |more: &str| {
        let text = format!("proxies:\n  - {{name: n, server: a.example, port: 443, password: p, {more}}}");
        parse(&text).unwrap().remove(0).outbound
    };
    assert_eq!(node("type: socks5, username: u, tls: true").unwrap_err(), "不支持 SOCKS5 over TLS");
    assert!(node("type: socks5, username: u").is_ok());
    assert_eq!(node("type: trojan, ss-opts: {enabled: true, method: x}").unwrap_err(), "不支持 Trojan 的 ss-opts");
    assert_eq!(node("type: hysteria2, ca: ./ca.pem").unwrap_err(), "不支持读取本机的证书文件");
    assert_eq!(node("type: hysteria2, ca-str: CERT").unwrap()["tls"]["certificate"], "CERT");
}

#[test]
fn websocket_asks_for_no_other_http() {
    let node = |network: &str| {
        let link = format!("vless://u@v.example:443?security=tls&type={network}&path=%2Fp&alpn=h2,http/1.1#n");
        parse(&link).unwrap().remove(0).outbound.unwrap()["tls"].get("alpn").cloned()
    };
    assert_eq!((node("ws"), node("httpupgrade")), (None, None));
    assert_eq!(node("grpc"), Some(json!(["h2", "http/1.1"])));
}

#[test]
fn other_bodies_are_errors() {
    for body in ["", "<html>https://login.example</html>", "proxies: []", "not a subscription"] {
        assert!(parse(body).is_err(), "{body:?}");
    }
}

#[test]
fn counts_what_comes_besides_the_nodes() {
    let count = |body: &str| {
        let extras = core_lib::parse::extras(body);
        (extras.rules, extras.groups)
    };
    assert_eq!(count("proxies: []\nproxy-groups:\n  - { name: A }\nrules:\n  - MATCH,A\n  - x\n"), (2, 1));
    assert_eq!(count("proxies: []\n"), (0, 0));
    assert_eq!(count("trojan://p@h.example:443#rules:"), (0, 0));
}

#[test]
fn keeps_plugins_from_naming_files() {
    let ss = |plugin: &str| {
        let link = format!("ss://YWVzLTEyOC1nY206cA==@a.example:1?plugin={plugin}#a");
        parse(&link).unwrap()[0].outbound.clone()
    };
    // Nothing said of the mode means a WebSocket.
    let usual = ss("v2ray-plugin%3Btls%3Bhost%3Dh.example").unwrap();
    assert_eq!(usual["plugin_opts"], "mode=websocket;host=h.example;path=/;tls");
    let clash = |host: &str| {
        let node = format!(
            "proxies:\n  - {{name: a, type: ss, server: a.example, port: 1, cipher: aes-128-gcm, password: p, \
             plugin: v2ray-plugin, plugin-opts: {{mode: websocket, host: '{host}'}}}}"
        );
        parse(&node).unwrap()[0].outbound.clone()
    };
    assert!(clash("h.example").is_ok() && clash("h;cert=/etc/x").is_err() && clash("h\\").is_err());
    let own = |opts: &str| {
        let node = json!({ "type": "shadowsocks", "tag": "a", "server": "a.example", "server_port": 1, "method": "aes-128-gcm",
                           "password": "p", "plugin": "v2ray-plugin", "plugin_opts": opts });
        parse(&json!({ "outbounds": [node] }).to_string()).unwrap()[0].outbound.clone()
    };
    assert!(own("mode=websocket;tls;host=a").is_ok());
    assert!(own("tls;cert=/etc/x").is_err() && own("tls;a\\;cert=/etc/x").is_err());
}

#[test]
fn reads_what_other_clients_take_for_granted() {
    let one = |link: &str| parse(link).unwrap()[0].outbound.clone().unwrap();
    let http = one("vless://u@a.example:1?type=tcp&headerType=http&host=h.example&path=/x#b");
    assert_eq!(http["transport"], json!({ "type": "http", "host": "h.example", "path": "/x" }));
    assert_eq!(one("tuic://u:p@a.example:1#c")["tls"]["alpn"], json!(["h3"]));
    assert_eq!(one("tuic://u:p@a.example:1?alpn=x#c")["tls"]["alpn"], json!(["x"]));
    // One no pattern can take is only a wrong password.
    let long = format!(
        "proxies:\n  - {{name: a, type: trojan, server: a.example, port: 1, password: {}}}",
        "1".repeat(1 << 20)
    );
    parse(&long).unwrap();
}

#[test]
fn reads_yaml_as_the_programs_that_write_it_mean_it() {
    let text = "base: &base { type: trojan, server: a.example, port: 443 }\nproxies:\n\
        \x20 - { <<: *base, name: no, password: !<str> 0123 }\n\
        \x20 - { <<: *base, name: on, password: yes, port: 444 }\n\
        \x20 - { <<: *base, name: \"\\U0001F1ED\\U0001F1F0 HK\", password: 1.10 }\n";
    let nodes = parse(text).unwrap();
    let shown: Vec<_> = nodes
        .iter()
        .map(|n| (n.name.as_str(), n.outbound.as_ref().unwrap()))
        .map(|(name, o)| (name, o["password"].as_str().unwrap(), o["server_port"].as_u64().unwrap()))
        .collect();
    assert_eq!(shown, [("no", "0123", 443), ("on", "yes", 444), ("🇭🇰 HK", "1.10", 443)]);
    // One odd value costs no node, and a mistake does not show the password next to it.
    let odd =
        "proxies:\n  - { name: 0123, name: 1_000, type: trojan, server: a.example, port: 1, password: p, x: 1e999 }\n";
    assert_eq!(parse(odd).unwrap()[0].name, "1_000");
    let odd = odd.replace("name: 1_000, ", "");
    assert_eq!(parse(&odd).unwrap()[0].name, "0123");
    let torn = "proxies:\n  - { name: a, type: trojan, server: a.example, password: secret\n  - b: [";
    assert!(!format!("{:#}", parse(torn).err().unwrap()).contains("secret"));
    // Many nodes that share what they have, and one text that would grow without an end.
    let many: String = (0..5000).map(|i| format!("  - {{ <<: *base, name: n{i}, password: p }}\n")).collect();
    let many = format!("base: &base {{ type: trojan, server: a.example, port: 443 }}\nproxies:\n{many}");
    assert_eq!(parse(&many).unwrap().len(), 5000);
    let bomb: String =
        (1..12).map(|i| format!("a{i}: &a{i} [{}]\n", vec![format!("*a{}", i - 1); 9].join(","))).collect();
    assert!(parse(&format!("a0: &a0 [x]\n{bomb}proxies: []\n")).is_err());
}

#[test]
fn makes_only_nodes_that_a_backup_may_hold() {
    let secret = "password: p, uuid: 00000000-0000-0000-0000-000000000001, psk: p, version: 4, cipher: aes-128-gcm, up: 1, down: 1, tls: true";
    let kinds = [
        "ss",
        "socks5",
        "vmess",
        "vless",
        "trojan",
        "hysteria",
        "hysteria2",
        "tuic",
        "anytls",
        "http",
        "snell",
        "naive",
    ];
    for kind in kinds {
        let text = format!("proxies:\n  - {{ name: n, type: {kind}, server: a.example, port: 443, {secret} }}\n");
        let text = if kind == "socks5" { text.replace(", tls: true", "") } else { text };
        let mut store = Store::default();
        store.add_manual("A", &text).unwrap();
        ok(&store.subscriptions[0].nodes[0]);
        let backup = Backup { template: json!({}), subscriptions: store.subscriptions, settings: None };
        assert_eq!(backup.stranger(), None, "{kind}");
    }
}

#[test]
fn hops_between_ports_at_times_that_change() {
    let node = |kind: &str, every: &str| {
        let rest = "server: a.example, port: 443, password: p, auth-str: p, up: 1, down: 1, ports: 20-30";
        let nodes = parse(&format!("proxies: [{{name: a, type: {kind}, {rest}, hop-interval: {every}}}]")).unwrap();
        let hop = |key: &str| ok(&nodes[0]).get(key).cloned().unwrap_or_default();
        (hop("hop_interval"), hop("hop_interval_max"))
    };
    assert_eq!(node("hysteria2", "15-30"), (json!("15s"), json!("30s")));
    assert_eq!(node("hysteria2", "20"), (json!("20s"), Value::Null));
    assert_eq!(node("hysteria2", "30-15"), (json!("30s"), Value::Null));
    assert_eq!(node("hysteria2", "often"), (Value::Null, Value::Null));
    // The older protocol has one time only.
    assert_eq!(node("hysteria", "15-30"), (json!("15s"), Value::Null));
}
