use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use core_lib::parse::{Node, parse};
use core_lib::share::{asked, link, picture, read};
use serde_json::json;

fn one(text: &str) -> Node {
    parse(text).unwrap().remove(0)
}

fn same(node: &Node) -> String {
    let link = link(node).unwrap();
    let back = one(&link);
    assert_eq!((&back.name, &back.outbound), (&node.name, &node.outbound), "{link}");
    link
}

#[test]
fn writes_links_that_read_the_same() {
    let vmess = |v: serde_json::Value| format!("vmess://{}", STANDARD.encode(v.to_string()));
    let links = [
        "vless://u@v.example:443?security=reality&pbk=key&sid=0123&fp=firefox&flow=xtls-rprx-vision&sni=s.example#%E9%A6%99%E6%B8%AF 01",
        "vless://u@v.example:80?type=ws&host=h.example&path=%2Fp%3Fed%3D2048#ws",
        "vless://u@v.example:443?security=tls&type=grpc&serviceName=a%2Fb&alpn=h2,http/1.1&allowInsecure=1#grpc",
        "vless://u@v.example:443?security=tls&type=httpupgrade&host=h.example&path=/x#up",
        "vless://u@a.example:1?type=tcp&headerType=http&host=h.example&path=/x#http",
        "vless://u@a.example:1?security=tls&type=h2&host=h.example&path=/x#h2",
        "trojan://p%40%3A%2F%23%3F%20+%25@[2001:db8::1]:443?sni=s.example#a%23b%26c",
        "ss://YWVzLTEyOC1nY206cC86QA==@a.example:1?plugin=obfs-local%3Bobfs%3Dhttp%3Bobfs-host%3Dh.example#ss",
        "ss://2022-blake3-aes-128-gcm:YWJj%2Bw%3D%3D@a.example:1#new",
        "hy2://p,1:x@h.example:443,20000-30000/?sni=s.example&obfs=salamander&obfs-password=o#hop",
        "tuic://u:p@a.example:1?congestion_control=bbr&udp_relay_mode=native#tuic",
        "anytls://p@a.example:8443?insecure=1&fp=chrome#any",
        "socks5://us:p%40@a.example:1080#socks",
        "socks5://a.example:1080#open",
        "https://us:p@a.example:8443#http",
        &vmess(json!({ "ps": "vm 1", "add": "a.example", "port": 443, "id": "u", "aid": 0, "scy": "auto", "net": "ws",
            "host": "h.example", "path": "/x", "tls": "tls", "sni": "s.example", "alpn": "h2" })),
        &vmess(json!({ "ps": "vm 2", "add": "a.example", "port": "80", "id": "u", "aid": "1", "net": "tcp",
            "type": "http", "host": "h.example" })),
    ];
    for text in links {
        same(&one(text));
    }
    // What only makes it faster is left out, and the node still shared.
    let clash =
        "proxies:\n  - {name: any, type: anytls, server: a.example, port: 1, password: p, idle-session-timeout: 30}";
    assert!(link(&one(clash)).unwrap().starts_with("anytls://p@a.example:1#"));
    let clash =
        "proxies:\n  - {name: fast, type: tuic, server: a.example, port: 1, uuid: u, password: p, reduce-rtt: true}";
    assert!(link(&one(clash)).unwrap().starts_with("tuic://u:p@a.example:1"));
}

#[test]
fn refuses_what_a_link_cannot_say() {
    let clash =
        |more: &str| one(&format!("proxies:\n  - {{name: a, type: trojan, server: a.example, port: 1, {more}}}"));
    assert!(link(&clash("password: p, disable-sni: true")).is_err());
    assert!(link(&clash("password: p, dialer-proxy: b")).is_err());
    assert_eq!(link(&clash("udp: true")).unwrap_err().to_string(), "缺少 password");
    let snell = "proxies:\n  - {name: a, type: snell, server: a.example, port: 1, psk: p, version: 4}";
    assert_eq!(link(&one(snell)).unwrap_err().to_string(), "暂不支持分享 snell 节点");
}

#[test]
fn reads_what_codes_hold() {
    let read = |texts: &[&str]| read(&texts.iter().map(|t| t.to_string()).collect::<Vec<_>>());
    let is = |text: &str, url: &str, name: &str| {
        let found = read(&[text]).unwrap();
        assert_eq!((found.url.as_deref(), found.name.as_str(), found.links.as_str()), (Some(url), name, ""), "{text}");
    };
    let url = "https://s.example/a?token=1&b=2";
    is(url, url, "");
    is(&format!("{url}#%E4%B8%BB%E5%8A%9B"), url, "主力");
    let short = "https://s.example:2096/?token=1";
    is(short, short, "");
    let inside = "https%3A%2F%2Fs.example%2Fa%3Ftoken%3D1%26b%3D2";
    is(&format!("clash://install-config?url={inside}&name=A%20B"), url, "A B");
    is(&format!("sing-box://import-remote-profile?url={inside}#A"), url, "A");
    is(&format!("sub://{}#A", STANDARD.encode(url)), url, "A");
    // Several nodes in one picture, and an address with a port that is a proxy.
    let nodes = ["trojan://p@a.example:443#a", "https://u:p@b.example:443#b"];
    assert_eq!(read(&nodes).unwrap().links, nodes.join("\n"));
    let says = |texts: &[&str]| read(texts).unwrap_err().to_string();
    assert_eq!(says(&[]), "图片里没有找到二维码");
    assert_eq!(says(&["ssr://abc"]), "不支持 ssr 协议");
    for other in ["hello", "WIFI:S:a;P:secret;;", "weixin://dl/x", "clash://install-config?url=file%3A%2F%2F%2Fetc"] {
        assert_eq!(says(&[other]), "二维码里不是订阅或节点", "{other}");
    }
}

#[test]
fn reads_what_a_page_asks_for() {
    let link = "clash://install-config?url=https%3A%2F%2Fs.example%2Fa%3Ftoken%3D1&name=A";
    let found = asked(link).unwrap();
    assert_eq!((found.url.as_deref(), found.name.as_str()), (Some("https://s.example/a?token=1"), "A"));
    for other in [
        "clash://install-config",
        "clash://install-config?url=file%3A%2F%2F%2Fetc",
        "sing-box://x?url=trojan%3A%2F%2Fp%40a",
    ] {
        assert!(asked(other).is_err(), "{other}");
    }
}

#[test]
fn draws_a_code() {
    assert!(picture("trojan://p@a.example:443#a").unwrap().starts_with("data:image/svg+xml;base64,"));
    assert!(picture(&"a".repeat(2900)).is_ok());
    assert!(picture(&"a".repeat(3000)).is_err());
}
