//! Share links (`vless://…`). Each becomes a Clash proxy, so the conversion rules live in one place.

use super::{Node, clash, decode_base64};
use crate::tr;
use percent_encoding::percent_decode_str;
use serde_json::{Value, json};
use std::collections::HashMap;
use url::Url;

pub fn parse(text: &str) -> Vec<Node> {
    text.lines().map(str::trim).filter(|l| l.contains("://") && !l.starts_with('#')).map(node).collect()
}

fn node(link: &str) -> Node {
    let scheme = link.split("://").next().unwrap_or_default().to_lowercase();
    let proxy = match scheme.as_str() {
        "vmess" => vmess(link),
        "ss" => shadowsocks(link),
        "vless" | "trojan" | "anytls" | "tuic" | "hysteria2" | "hy2" => standard(link, &scheme),
        "hysteria" => hysteria(link),
        "snell" => snell(link),
        "naive+https" | "naive+quic" => naive(link, &scheme),
        "socks" | "socks5" => plain(link, &scheme),
        "http" | "https" if is_proxy(link) => plain(link, &scheme),
        _ => return broken(link, &scheme, tr!("不支持 {scheme} 协议", "the protocol {scheme} is not supported")),
    };
    proxy.map(|p| clash::node(&p)).unwrap_or_else(|| broken(link, &scheme, tr!("链接格式错误", "malformed link")))
}

/// Never quotes the link itself: it holds the credentials.
fn broken(link: &str, scheme: &str, reason: String) -> Node {
    let name = link.split_once('#').map(|(_, n)| decode(n)).filter(|n| !n.is_empty());
    Node { name: name.unwrap_or_else(|| scheme.into()), protocol: scheme.into(), outbound: Err(reason) }
}

fn decode(s: &str) -> String {
    percent_decode_str(s).decode_utf8_lossy().into_owned()
}

fn host(url: &Url) -> Option<String> {
    Some(url.host_str()?.trim_matches(['[', ']']).to_owned())
}

/// Takes the ports out of `hysteria2://password@host:443,20000-30000/`, which is no address otherwise,
/// and leaves the first in their place.
fn split_ports(link: &str) -> Option<(String, String)> {
    let start = link.find("://")? + 3;
    let end = link[start..].find(['/', '?', '#']).map_or(link.len(), |i| start + i);
    let at = link[start..end].rfind('@').map_or(start, |i| start + i + 1);
    let colon = at + link[at..end].rfind(':')? + 1;
    let ports = &link[colon..end];
    let first = ports.split([',', '-']).next().filter(|first| *first != ports)?;
    Some((format!("{}{first}{}", &link[..colon], &link[end..]), ports.to_owned()))
}

/// `hysteria://host:port?auth=…&peer=…&upmbps=…&downmbps=…&obfs=xplus&obfsParam=…`
fn hysteria(link: &str) -> Option<Value> {
    let (url, name, get) = open(link)?;
    // The standard has the password apart from the kind, and some links have it in its place.
    let obfs = get("obfsParam").or_else(|| get("obfs").filter(|o| o != "xplus"));
    Some(json!({
        "name": name, "type": "hysteria", "server": host(&url)?, "port": url.port().unwrap_or(443),
        "protocol": get("protocol"), "auth-str": get("auth"), "obfs": obfs, "ports": get("mport"),
        "up": get("upmbps").or_else(|| get("up")), "down": get("downmbps").or_else(|| get("down")),
        "sni": get("peer").or_else(|| get("sni")), "alpn": get("alpn").map(|a| a.split(',').map(str::to_owned).collect::<Vec<_>>()),
        "skip-cert-verify": get("insecure").is_some_and(|v| v == "1" || v == "true"),
    }))
}

/// `snell://psk@host:port?version=4&obfs=http&obfs-host=…`
fn snell(link: &str) -> Option<Value> {
    let (url, name, get) = open(link)?;
    let psk = Some(decode(url.username())).filter(|psk| !psk.is_empty()).or_else(|| get("psk"));
    Some(json!({
        "name": name, "type": "snell", "server": host(&url)?, "port": url.port()?, "psk": psk,
        "version": get("version"), "userkey": get("userkey"), "mode": get("mode"), "reuse": get("reuse"),
        "obfs-opts": { "mode": get("obfs"), "host": get("obfs-host") },
    }))
}

/// `naive+https://user:password@host:port`
fn naive(link: &str, scheme: &str) -> Option<Value> {
    let (url, name, get) = open(link)?;
    Some(json!({
        "name": name, "type": "naive", "server": host(&url)?, "port": url.port().unwrap_or(443),
        "username": decode(url.username()), "password": url.password().map(decode), "sni": get("sni"),
        "protocol": scheme.trim_start_matches("naive+"),
    }))
}

/// The address in a link, what the node is called, and what each key of its query says.
fn open(link: &str) -> Option<(Url, String, impl Fn(&str) -> Option<String>)> {
    let url = Url::parse(link).ok()?;
    let name = url.fragment().map(decode).filter(|n| !n.is_empty()).or_else(|| host(&url))?;
    let query: HashMap<String, String> = url.query_pairs().into_owned().collect();
    Some((url, name, move |key: &str| query.get(key).filter(|v| !v.is_empty()).cloned()))
}

fn standard(link: &str, scheme: &str) -> Option<Value> {
    let split = split_ports(link).filter(|_| matches!(scheme, "hysteria2" | "hy2"));
    let (link, ports) = split.map_or((link.to_owned(), None), |(link, ports)| (link, Some(ports)));
    let url = Url::parse(&link).ok()?;
    let q: HashMap<String, String> = url.query_pairs().into_owned().collect();
    let get = |keys: &[&str]| keys.iter().find_map(|k| q.get(*k)).filter(|v| !v.is_empty()).cloned();
    let on = |keys: &[&str]| get(keys).is_some_and(|v| v == "1" || v == "true");

    let user = decode(url.username());
    let pass = url.password().map(decode);
    let kind = if scheme == "hy2" { "hysteria2" } else { scheme };
    let (uuid, password) = match kind {
        "vless" => (Some(user), None),
        "tuic" => (Some(user), pass),
        _ => (None, Some(pass.map(|p| format!("{user}:{p}")).unwrap_or(user))),
    };
    let server = host(&url)?;
    let name = url.fragment().map(decode).filter(|n| !n.is_empty()).unwrap_or_else(|| server.clone());
    let security = get(&["security"]).unwrap_or_default();
    let ws_host = get(&["host"]);
    let looks_like_http = get(&["headerType"]).is_some_and(|h| h == "http");
    let network = get(&["type"]).map(|t| if t == "raw" { "tcp".into() } else { t });
    let network =
        if looks_like_http && network.as_deref().is_none_or(|n| n == "tcp") { Some("http".into()) } else { network };
    let upgrade = network.as_deref() == Some("httpupgrade");
    let path = get(&["path"]);

    Some(json!({
        "name": name, "type": kind, "server": server, "port": url.port().unwrap_or(443),
        "uuid": uuid, "password": password,
        "flow": get(&["flow"]), "encryption": get(&["encryption"]),
        // Only REALITY has such a key, and some links do not say more.
        "tls": security == "tls" || security == "reality" || get(&["pbk"]).is_some(),
        "sni": get(&["sni", "peer"]), "skip-cert-verify": on(&["allowInsecure", "insecure", "allow_insecure"]),
        "alpn": get(&["alpn"]).map(|a| a.split(',').map(str::to_owned).collect::<Vec<_>>()),
        "client-fingerprint": get(&["fp"]), "fingerprint": get(&["pinSHA256"]),
        "reality-opts": { "public-key": get(&["pbk"]), "short-id": get(&["sid"]) },
        "network": if upgrade { Some("ws".into()) } else { network },
        "ws-opts": { "path": path, "headers": ws_host.as_ref().map(|h| json!({ "Host": h })), "v2ray-http-upgrade": upgrade },
        "h2-opts": { "path": path, "host": ws_host.as_ref().map(|h| vec![h]) },
        "http-opts": { "path": path, "headers": ws_host.as_ref().map(|h| json!({ "Host": h })) },
        "grpc-opts": { "grpc-service-name": get(&["serviceName"]) },
        "ports": get(&["mport"]).or(ports), "obfs": get(&["obfs"]).filter(|o| o != "none"), "obfs-password": get(&["obfs-password"]),
        "congestion-controller": get(&["congestion_control"]), "udp-relay-mode": get(&["udp_relay_mode"]),
    }))
}

/// Whether an address is that of a proxy, and not of a page that a subscription mentions.
pub(crate) fn is_proxy(link: &str) -> bool {
    let Ok(url) = Url::parse(link) else { return true };
    let address = link.split(['#', '?']).next().unwrap_or_default().trim_end_matches('/');
    // The port may be the scheme's own, which `url` leaves out.
    let has_port = address.rsplit_once(':').is_some_and(|(_, port)| port.parse::<u16>().is_ok());
    url.path().len() <= 1 && (has_port || !url.username().is_empty())
}

/// `socks5://user:password@host:port`, also with the user and the password in base64, and the same
/// for `http` and `https`.
fn plain(link: &str, scheme: &str) -> Option<Value> {
    let url = Url::parse(link).ok()?;
    let (user, password) = match url.password() {
        Some(password) => (decode(url.username()), decode(password)),
        None => {
            let user = decode(url.username());
            let both = decode_base64(&user).and_then(|b| b.split_once(':').map(|(u, p)| (u.to_owned(), p.to_owned())));
            both.unwrap_or((user, String::new()))
        }
    };
    let is_http = scheme.starts_with("http");
    let usual = if is_http { url.port_or_known_default()? } else { 1080 };
    let server = host(&url)?;
    let name = url.fragment().map(decode).filter(|n| !n.is_empty()).unwrap_or_else(|| server.clone());
    Some(json!({
        "name": name, "type": if is_http { "http" } else { "socks5" }, "server": server,
        "port": url.port().unwrap_or(usual), "username": user, "password": password, "tls": scheme == "https",
    }))
}

/// The v2rayN format: base64 of a JSON object.
fn vmess(link: &str) -> Option<Value> {
    let v: Value = serde_json::from_str(&decode_base64(link.split_once("://")?.1)?).ok()?;
    let host = v["host"].as_str().filter(|h| !h.is_empty());
    let headers = host.map(|h| json!({ "Host": h }));
    let network = v["net"].as_str().filter(|n| !n.is_empty()).unwrap_or("tcp");
    let network = if network == "tcp" && v["type"] == "http" { "http" } else { network };
    let upgrade = network == "httpupgrade";
    Some(json!({
        "name": v["ps"], "type": "vmess", "server": v["add"], "port": v["port"],
        "uuid": v["id"], "alterId": v["aid"], "cipher": v["scy"],
        "tls": v["tls"] == "tls", "sni": v["sni"].as_str().filter(|s| !s.is_empty()).or(host),
        "alpn": v["alpn"].as_str().filter(|a| !a.is_empty()).map(|a| a.split(',').collect::<Vec<_>>()),
        "client-fingerprint": v["fp"],
        "network": if upgrade { "ws" } else { network },
        "ws-opts": { "path": v["path"], "headers": headers, "v2ray-http-upgrade": upgrade },
        "h2-opts": { "path": v["path"], "host": host.map(|h| vec![h]) },
        "http-opts": { "path": v["path"], "headers": headers },
        "grpc-opts": { "grpc-service-name": v["path"] },
    }))
}

/// `ss://base64(method:password)@host:port`, the same unencoded, or everything in base64.
fn shadowsocks(link: &str) -> Option<Value> {
    let (body, name) = link.split_once('#').unwrap_or((link, ""));
    let body = body.split_once("://")?.1;
    let full = if body.contains('@') { body.to_owned() } else { decode_base64(body)? };
    let (user, address) = full.rsplit_once('@')?;
    let user = decode(user);
    let user = if user.contains(':') { user } else { decode_base64(&user)? };
    let (cipher, password) = user.split_once(':')?;
    let url = Url::parse(&format!("ss://{address}")).ok()?;
    let server = host(&url)?;

    let plugin = url.query_pairs().find(|(k, _)| k == "plugin").map(|(_, v)| v.into_owned()).unwrap_or_default();
    let mut parts = plugin.split(';');
    let plugin = parts.next().unwrap_or_default().to_owned();
    let opts: HashMap<&str, &str> = parts.map(|o| o.split_once('=').unwrap_or((o, "true"))).collect();
    let plugin = if plugin == "obfs-local" || plugin == "simple-obfs" { "obfs".into() } else { plugin };
    Some(json!({
        "name": if name.is_empty() { server.clone() } else { decode(name) },
        "type": "ss", "server": server, "port": url.port()?, "cipher": cipher, "password": password,
        "plugin": plugin,
        "plugin-opts": {
            "mode": opts.get("obfs").or(opts.get("mode")), "path": opts.get("path"),
            "host": opts.get("obfs-host").or(opts.get("host")), "tls": opts.contains_key("tls"),
            "version": opts.get("version"), "password": opts.get("password"),
        },
    }))
}
