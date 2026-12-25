use base64::{Engine, engine::general_purpose::STANDARD};
use core_lib::parse::{Node, parse};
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
fn singbox_takes_only_proxies() {
    let nodes = parse(
        r#"{"outbounds":[{"type":"direct","tag":"d"},{"type":"tor","tag":"t","executable_path":"/bin/x"},
            {"type":"selector","tag":"s","outbounds":["n"]},{"type":"trojan","tag":"n","server":"h","server_port":1,"password":"p"}]}"#,
    )
    .unwrap();
    assert_eq!(nodes.len(), 1);
    assert_eq!(nodes[0].name, "n");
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
