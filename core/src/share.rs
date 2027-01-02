//! What goes from one device to another as a QR code: the link of a node or of a subscription.

use crate::chain;
use crate::parse::{self, Node};
use crate::tr;
use anyhow::{Context, Result, anyhow, bail};
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use qrcodegen::{QrCode, QrCodeEcc};
use serde_json::{Value, json};
use std::fmt::Write;
use url::Url;

/// What has a meaning of its own in no part of an address.
const PLAIN: &AsciiSet = &NON_ALPHANUMERIC.remove(b'-').remove(b'.').remove(b'_').remove(b'~');
/// What links have no place for, and a node works without.
const EXTRAS: [&str; 12] = [
    "idle_session_check_interval",
    "idle_session_timeout",
    "min_idle_session",
    "multiplex",
    "packet_encoding",
    "udp_over_tcp",
    "up_mbps",
    "down_mbps",
    "hop_interval",
    "hop_interval_max",
    "heartbeat",
    "zero_rtt_handshake",
];
/// The kinds [`write`] knows.
const SHARED: [&str; 9] = ["anytls", "http", "hysteria2", "shadowsocks", "socks", "trojan", "tuic", "vless", "vmess"];
/// The light edge a reader needs around a code, in modules.
const EDGE: i32 = 4;

/// The share link of a node, as other apps read it.
pub fn link(node: &Node) -> Result<String> {
    let outbound = node.outbound.as_ref().map_err(|issue| anyhow!("{issue}"))?;
    // One made of two others is no kind of its own.
    if chain::ends(outbound).is_none() && !SHARED.contains(&outbound["type"].as_str().unwrap_or_default()) {
        bail!(tr!("暂不支持分享 {} 节点", "Sharing {} nodes is not supported yet", node.protocol));
    }
    let link = write(outbound, &node.name).filter(|link| {
        // What a link cannot say would be missing on the other device, and nobody there would know why.
        let back = parse::parse(link).ok().and_then(|mut nodes| nodes.pop()).filter(|n| n.name == node.name);
        back.and_then(|n| n.outbound.ok()).is_some_and(|back| essence(&back) == essence(outbound))
    });
    link.context(tr!("这个节点的设置写不成分享链接", "A share link cannot hold the settings of this node"))
}

fn essence(outbound: &Value) -> Value {
    let mut outbound = outbound.clone();
    if let Some(all) = outbound.as_object_mut() {
        all.retain(|key, _| !EXTRAS.contains(&key.as_str()));
    }
    outbound
}

fn enc(text: &str) -> String {
    utf8_percent_encode(text, PLAIN).to_string()
}

fn write(o: &Value, name: &str) -> Option<String> {
    let text = |v: &Value| v.as_str().map(str::to_owned).filter(|t| !t.is_empty());
    let server = o["server"].as_str()?;
    let server = if server.contains(':') { format!("[{server}]") } else { server.to_owned() };
    let ports: Vec<&str> = o["server_ports"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let port = o["server_port"].as_u64().or_else(|| ports.first()?.split(':').next()?.parse().ok())?;
    let (tls, transport) = (&o["tls"], &o["transport"]);
    let kind = o["type"].as_str()?;
    let user = |key: &str| o[key].as_str().map(enc).unwrap_or_default();

    let (scheme, who) = match kind {
        "vmess" => return vmess(o, name, port),
        "shadowsocks" => {
            let (method, password) = (o["method"].as_str()?, o["password"].as_str()?);
            // The keys of the newer methods are base64 already, and stand as they are.
            let is_new = method.starts_with("2022-");
            let both = format!("{method}:{password}");
            ("ss", if is_new { format!("{}:{}", enc(method), enc(password)) } else { URL_SAFE_NO_PAD.encode(both) })
        }
        "vless" => (kind, user("uuid")),
        "trojan" | "anytls" | "hysteria2" => (kind, user("password")),
        "tuic" => (kind, format!("{}:{}", user("uuid"), user("password"))),
        "socks" | "http" => {
            let scheme =
                if kind == "socks" { "socks5" } else { ["http", "https"][usize::from(tls["enabled"] == true)] };
            let has_user = o["username"].is_string();
            (scheme, if has_user { format!("{}:{}", user("username"), user("password")) } else { String::new() })
        }
        _ => return None,
    };

    let mut q: Vec<(&str, Option<String>)> = vec![];
    if kind == "shadowsocks" {
        q.push(("plugin", text(&o["plugin"]).map(|p| format!("{p};{}", o["plugin_opts"].as_str().unwrap_or("")))));
    }
    if matches!(kind, "vless" | "trojan") {
        q.push(("encryption", (kind == "vless").then(|| "none".into())));
        q.push(("flow", text(&o["flow"])));
        let is_reality = tls["reality"]["enabled"] == true;
        let security = if is_reality { "reality" } else { ["none", "tls"][usize::from(tls["enabled"] == true)] };
        q.push(("security", Some(security.into())));
        q.push(("pbk", text(&tls["reality"]["public_key"])));
        q.push(("sid", text(&tls["reality"]["short_id"])));
        q.extend(way(transport)?);
    }
    if !matches!(kind, "shadowsocks" | "socks" | "http") {
        q.push(("sni", text(&tls["server_name"])));
        let alpn = tls["alpn"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>();
        q.push(("alpn", (!alpn.is_empty()).then(|| alpn.join(","))));
        q.push(("fp", text(&tls["utls"]["fingerprint"])));
        // Each app looks for another of these.
        for key in ["insecure", "allowInsecure", "allow_insecure"] {
            q.push((key, (tls["insecure"] == true).then(|| "1".into())));
        }
        q.push(("obfs", text(&o["obfs"]["type"])));
        q.push(("obfs-password", text(&o["obfs"]["password"])));
        let ranges = ports.iter().map(|r| match r.split_once(':') {
            Some((from, to)) if from == to => from.to_owned(),
            _ => r.replace(':', "-"),
        });
        q.push(("mport", (!ports.is_empty()).then(|| ranges.collect::<Vec<_>>().join(","))));
        q.push(("congestion_control", text(&o["congestion_control"])));
        q.push(("udp_relay_mode", text(&o["udp_relay_mode"])));
    }
    let q: Vec<String> = q.into_iter().filter_map(|(key, value)| Some(format!("{key}={}", enc(&value?)))).collect();
    let q = if q.is_empty() { String::new() } else { format!("?{}", q.join("&")) };
    let at = if who.is_empty() { "" } else { "@" };
    // Without a slash some apps take the plugin for a part of the port.
    let slash = if kind == "shadowsocks" && !q.is_empty() { "/" } else { "" };
    Some(format!("{scheme}://{who}{at}{server}:{port}{slash}{q}#{}", enc(name)))
}

/// What carries the connection, as the queries of links name it. `None` for one they have no name for.
fn way(transport: &Value) -> Option<Vec<(&'static str, Option<String>)>> {
    let Transport { net, host, path, is_plain_http } = Transport::of(transport)?;
    let path_key = if net == "grpc" { "serviceName" } else { "path" };
    Some(vec![
        ("type", Some(net.into())),
        ("headerType", is_plain_http.then(|| "http".into())),
        ("host", host),
        (path_key, path),
    ])
}

struct Transport {
    net: &'static str,
    host: Option<String>,
    path: Option<String>,
    /// HTTP without the second version, which links call a dress of TCP.
    is_plain_http: bool,
}

impl Transport {
    fn of(t: &Value) -> Option<Self> {
        let text = |v: &Value| v.as_str().map(str::to_owned).filter(|t| !t.is_empty());
        let (net, host, path) = match t["type"].as_str() {
            None => ("tcp", None, None),
            Some("ws") => {
                let path = text(&t["path"]).unwrap_or("/".into());
                let early = t["max_early_data"].as_u64().map(|size| {
                    let and = if path.contains('?') { '&' } else { '?' };
                    format!("{path}{and}ed={size}")
                });
                ("ws", text(&t["headers"]["Host"]), Some(early.unwrap_or(path)))
            }
            Some("httpupgrade") => ("httpupgrade", text(&t["host"]), text(&t["path"])),
            Some("grpc") => ("grpc", None, text(&t["service_name"])),
            Some("http") if t["host"].is_array() => ("h2", text(&t["host"][0]), text(&t["path"])),
            Some("http") => ("tcp", text(&t["host"]), text(&t["path"])),
            Some(_) => return None,
        };
        let is_plain_http = net == "tcp" && t["type"] == "http";
        Some(Self { net, host, path, is_plain_http })
    }
}

/// The v2rayN format.
fn vmess(o: &Value, name: &str, port: u64) -> Option<String> {
    let Transport { net, host, path, is_plain_http } = Transport::of(&o["transport"])?;
    let tls = &o["tls"];
    let alpn: Vec<&str> = tls["alpn"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let v = json!({
        "v": "2", "ps": name, "add": o["server"], "port": port.to_string(), "id": o["uuid"],
        "aid": o["alter_id"].as_u64().unwrap_or(0).to_string(), "scy": o["security"], "net": net,
        "type": if is_plain_http { "http" } else { "none" }, "host": host.unwrap_or_default(),
        "path": path.unwrap_or_default(), "tls": if tls["enabled"] == true { "tls" } else { "" },
        "sni": tls["server_name"].as_str().unwrap_or_default(), "alpn": alpn.join(","),
        "fp": tls["utls"]["fingerprint"].as_str().unwrap_or_default(),
    });
    Some(format!("vmess://{}", STANDARD.encode(v.to_string())))
}

/// The QR code of a text, as a picture for `src`. It is black on white in the dark too, or many a phone could
/// not read it.
pub fn picture(text: &str) -> Result<String> {
    let code = QrCode::encode_text(text, QrCodeEcc::Medium)
        .or_else(|_| QrCode::encode_text(text, QrCodeEcc::Low))
        .ok()
        .context(tr!("内容太长，放不进二维码", "Too long for a QR code"))?;
    let size = code.size() + 2 * EDGE;
    let mut dark = String::new();
    for (x, y) in (0..code.size()).flat_map(|y| (0..code.size()).map(move |x| (x, y))) {
        if code.get_module(x, y) {
            write!(dark, "M{},{}h1v1h-1z", x + EDGE, y + EDGE)?;
        }
    }
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="0 0 {size} {size}" shape-rendering="crispEdges"><rect width="{size}" height="{size}" fill="#fff"/><path d="{dark}" fill="#000"/></svg>"##
    );
    Ok(format!("data:image/svg+xml;base64,{}", STANDARD.encode(svg)))
}

/// What there is in codes that were read.
#[derive(Debug, Default, PartialEq)]
pub struct Found {
    /// The address of a subscription.
    pub url: Option<String>,
    /// What that is called there, or empty.
    pub name: String,
    /// The links of nodes, one to a line.
    pub links: String,
}

/// Makes sense of the texts of the codes in one picture.
pub fn read(texts: &[String]) -> Result<Found> {
    if texts.is_empty() {
        bail!(tr!("图片里没有找到二维码", "There is no QR code in the picture"));
    }
    if let Some((url, name)) = texts.iter().find_map(|text| subscription(text.trim())) {
        return Ok(Found { url: Some(url), name, links: String::new() });
    }
    let other = || tr!("二维码里不是订阅或节点", "The QR code holds neither a subscription nor a node");
    let nodes = |text: &String| parse::parse(text).unwrap_or_default();
    let is_node = |text: &&String| nodes(text).iter().any(|n| n.outbound.is_ok());
    let links: Vec<&str> = texts.iter().filter(is_node).map(|text| text.trim()).collect();
    if links.is_empty() {
        // A link that is one of a node, but of no use here, has a reason.
        let known = [
            "ss",
            "ssr",
            "vmess",
            "vless",
            "trojan",
            "hysteria",
            "hysteria2",
            "hy2",
            "tuic",
            "anytls",
            "snell",
            "naive",
        ];
        let nodes = texts.iter().flat_map(nodes).filter(|n| known.contains(&n.protocol.as_str()));
        bail!(nodes.filter_map(|n| n.outbound.err()).next().unwrap_or_else(other));
    }
    Ok(Found { links: links.join("\n"), ..Found::default() })
}

/// What a page asks the app to add with a link of another app's kind, as `clash://install-config?url=…`.
pub fn asked(link: &str) -> Result<Found> {
    let (url, name) = subscription(link.trim())
        .context(tr!("网页打开的链接里没有订阅网址", "The link a page opened has no address of a subscription"))?;
    Ok(Found { url: Some(url), name, links: String::new() })
}

/// The address and the name of a subscription, by itself or in a link that opens an app with it, as
/// `clash://install-config?url=…`.
fn subscription(text: &str) -> Option<(String, String)> {
    let is_page = |address: &str| address.starts_with("https://") || address.starts_with("http://");
    let after_hash = |text: &str| {
        text.split_once('#')
            .map(|(_, name)| percent_decode_str(name).decode_utf8_lossy().into_owned())
            .unwrap_or_default()
    };
    if is_page(text) {
        let url = text.split('#').next().unwrap_or(text);
        // A proxy has nothing to ask for: `https://a.example:2096/?token=…` is a page all the same.
        let asks = Url::parse(url).is_ok_and(|u| u.query().is_some() && u.username().is_empty());
        return (asks || !parse::is_proxy(text)).then(|| (url.to_owned(), after_hash(text)));
    }
    let (scheme, rest) = text.split_once("://")?;
    if scheme == "sub" {
        let url = parse::decode_base64(rest.split(['#', '?']).next()?).filter(|url| is_page(url))?;
        return Some((url, after_hash(text)));
    }
    let opened = Url::parse(text).ok()?;
    let get = |key: &str| opened.query_pairs().find(|(k, _)| k == key).map(|(_, value)| value.into_owned());
    let url = get("url").filter(|url| is_page(url))?;
    Some((url, get("name").unwrap_or_else(|| after_hash(text))))
}
