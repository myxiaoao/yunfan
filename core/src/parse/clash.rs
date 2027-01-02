use super::Node;
use crate::chain;
use crate::tr;
use serde_json::{Map, Value, json};

type Convert<T> = Result<T, String>;

pub fn parse(doc: &Value) -> Vec<Node> {
    let mut nodes: Vec<Node> = doc["proxies"].as_array().into_iter().flatten().map(node).collect();
    chain::join(&mut nodes);
    nodes
}

/// Converts one Clash proxy. Share links are first turned into this shape too.
pub fn node(p: &Value) -> Node {
    let protocol = text(p, "type").unwrap_or_default();
    Node { name: text(p, "name").unwrap_or_else(|| protocol.clone()), outbound: outbound(p, &protocol), protocol }
}

fn outbound(p: &Value, protocol: &str) -> Convert<Value> {
    let mut o = Map::new();
    let kind = match protocol {
        "ss" => "shadowsocks",
        "socks5" => "socks",
        "vmess" | "vless" | "trojan" | "hysteria" | "hysteria2" | "tuic" | "anytls" | "http" | "snell" | "naive" => {
            protocol
        }
        other => return Err(tr!("不支持 {other} 协议", "the protocol {other} is not supported")),
    };
    o.insert("type".into(), json!(kind));
    o.insert("server".into(), json!(need(p, "server")?));
    o.insert(
        "server_port".into(),
        json!(number(p, "port").filter(|n| (1..=65535).contains(n)).ok_or(tr!("端口无效", "invalid port"))?),
    );

    match protocol {
        "ss" => shadowsocks(p, &mut o)?,
        "vmess" => {
            o.insert("uuid".into(), json!(need(p, "uuid")?));
            let cipher = text(p, "cipher").unwrap_or("auto".into());
            // With TLS the kernel takes `auto` for no encryption at all, which many servers refuse.
            let is_open = cipher == "auto" && flag(p, "tls");
            o.insert("security".into(), json!(if is_open { "aes-128-gcm" } else { &cipher }));
            o.insert("alter_id".into(), json!(number(p, "alterId").unwrap_or(0)));
        }
        "vless" => vless(p, &mut o)?,
        "trojan" | "anytls" => {
            if flag(&p["ss-opts"], "enabled") {
                return Err(tr!("不支持 Trojan 的 ss-opts", "ss-opts of Trojan are not supported"));
            }
            o.insert("password".into(), json!(need(p, "password")?));
        }
        "hysteria" => hysteria(p, &mut o)?,
        "hysteria2" => hysteria2(p, &mut o)?,
        "snell" => snell(p, &mut o)?,
        "naive" => naive(p, &mut o)?,
        "tuic" => tuic(p, &mut o)?,
        _ => {
            put(&mut o, "username", text(p, "username"));
            put(&mut o, "password", text(p, "password"));
        }
    }
    if protocol == "anytls" {
        put(&mut o, "idle_session_check_interval", seconds(p, "idle-session-check-interval"));
        put(&mut o, "idle_session_timeout", seconds(p, "idle-session-timeout"));
        put(&mut o, "min_idle_session", number(p, "min-idle-session"));
    }
    if matches!(protocol, "vmess" | "vless") {
        put(&mut o, "packet_encoding", text(p, "packet-encoding"));
    }
    if matches!(protocol, "vmess" | "vless" | "trojan") {
        put(&mut o, "transport", transport(p)?);
    }
    put(&mut o, "tls", tls(p, protocol)?);
    put(&mut o, "multiplex", multiplex(p));
    // The name of another node there, until `chain::join` has seen them all.
    put(&mut o, "detour", text(p, "dialer-proxy"));
    Ok(Value::Object(o))
}

fn shadowsocks(p: &Value, o: &mut Map<String, Value>) -> Convert<()> {
    let cipher = need(p, "cipher")?.to_lowercase();
    let method = if cipher == "chacha20-poly1305" { "chacha20-ietf-poly1305".into() } else { cipher };
    o.insert("method".into(), json!(method));
    o.insert("password".into(), json!(need(p, "password")?));
    if flag(p, "udp-over-tcp") {
        o.insert("udp_over_tcp".into(), json!(true));
    }
    let Some(plugin) = text(p, "plugin") else { return Ok(()) };
    let opts = &p["plugin-opts"];
    let mode = text(opts, "mode");
    let host = text(opts, "host").unwrap_or_default();
    if plugin == SHADOW_TLS {
        return put_shadow_tls(p, opts, o);
    }
    let (name, options) = match plugin.as_str() {
        "obfs" => ("obfs-local", vec![("obfs", mode.unwrap_or_default()), ("obfs-host", host)]),
        "v2ray-plugin" => {
            let path = text(opts, "path").unwrap_or("/".into());
            let mode = mode.unwrap_or("websocket".into());
            ("v2ray-plugin", vec![("mode", mode), ("host", host), ("path", path)])
        }
        other => return Err(tr!("不支持 {other} 插件", "the plugin {other} is not supported")),
    };
    // They end an option, and another could name a file of this Mac.
    if options.iter().any(|(_, value)| value.contains([';', '\\'])) {
        return Err(tr!("{name} 插件的参数无效", "invalid options for the plugin {name}"));
    }
    let mut options: Vec<String> = options.into_iter().map(|(key, value)| format!("{key}={value}")).collect();
    options.extend((name == "v2ray-plugin" && flag(opts, "tls")).then(|| "tls".into()));
    o.insert("plugin".into(), json!(name));
    o.insert("plugin_opts".into(), json!(options.join(";")));
    Ok(())
}

fn vless(p: &Value, o: &mut Map<String, Value>) -> Convert<()> {
    if text(p, "encryption").is_some_and(|e| e != "none") {
        return Err(tr!("不支持 VLESS Encryption", "VLESS Encryption is not supported"));
    }
    o.insert("uuid".into(), json!(need(p, "uuid")?));
    // The ending only lets UDP to port 443 through, which the kernel always does.
    match text(p, "flow").map(|f| f.trim_end_matches("-udp443").to_owned()) {
        Some(flow) if flow != "xtls-rprx-vision" => {
            return Err(tr!("不支持 flow {flow}", "flow {flow} is not supported"));
        }
        flow => put(o, "flow", flow),
    }
    Ok(())
}

/// What providers call it, among the plugins of Shadowsocks and the ways Snell hides.
const SHADOW_TLS: &str = "shadow-tls";

/// For the kernel that is an outbound of its own, which [`config::build`] makes of this.
///
/// [`config::build`]: crate::config::build
fn put_shadow_tls(p: &Value, opts: &Value, o: &mut Map<String, Value>) -> Convert<()> {
    let as_node = json!({
        "sni": need(opts, "host")?, "alpn": opts.get("alpn"), "skip-cert-verify": opts.get("skip-cert-verify"),
        "fingerprint": opts.get("fingerprint"), "client-fingerprint": p.get("client-fingerprint"),
    });
    let mut hull = Map::new();
    hull.insert("version".into(), json!(number(opts, "version").unwrap_or(2)));
    put(&mut hull, "password", text(opts, "password"));
    put(&mut hull, "tls", tls(&as_node, SHADOW_TLS)?);
    o.insert(crate::config::SHADOW_TLS.into(), Value::Object(hull));
    Ok(())
}

fn snell(p: &Value, o: &mut Map<String, Value>) -> Convert<()> {
    let version = match number(p, "version").unwrap_or(1) {
        // The same on the wire, but for what the kernel leaves out.
        4 | 5 => 4,
        6 => 6,
        other => return Err(tr!("不支持 Snell v{other}", "Snell v{other} is not supported")),
    };
    o.insert("version".into(), json!(version));
    o.insert("psk".into(), json!(need(p, "psk")?));
    put(o, "userkey", text(p, "userkey"));
    put(o, "reuse", flag(p, "reuse").then_some(true));
    put(o, "mode", text(p, "mode"));
    let opts = &p["obfs-opts"];
    match text(opts, "mode").as_deref() {
        None | Some("none") => {}
        Some(SHADOW_TLS) => put_shadow_tls(p, opts, o)?,
        Some("http") if version == 4 => {
            o.insert("obfs_mode".into(), json!("http"));
            put(o, "obfs_host", text(opts, "host"));
        }
        Some(other) => return Err(tr!("不支持 {other} 混淆", "the obfuscation {other} is not supported")),
    }
    Ok(())
}

fn naive(p: &Value, o: &mut Map<String, Value>) -> Convert<()> {
    put(o, "username", text(p, "username"));
    put(o, "password", text(p, "password"));
    match text(p, "protocol").as_deref() {
        None | Some("https") => {}
        Some("quic") => {
            o.insert("quic".into(), json!(true));
        }
        Some(other) => return Err(tr!("不支持 {other} 传输", "the transport {other} is not supported")),
    }
    if flag(p, "udp-over-tcp") {
        let version = number(p, "udp-over-tcp-version").unwrap_or(1);
        o.insert("udp_over_tcp".into(), json!({ "enabled": true, "version": version }));
    }
    Ok(())
}

fn hysteria(p: &Value, o: &mut Map<String, Value>) -> Convert<()> {
    if let Some(other) = text(p, "protocol").or_else(|| text(p, "obfs-protocol")).filter(|kind| kind != "udp") {
        return Err(tr!("不支持 {other} 传输", "the transport {other} is not supported"));
    }
    put(o, "auth", text(p, "auth"));
    put(o, "auth_str", text(p, "auth-str").or_else(|| text(p, "auth_str")));
    for (key, other) in [("up", "up-speed"), ("down", "down-speed")] {
        match mbps(p, key).or_else(|| number(p, other)) {
            Some(speed) => o.insert(format!("{key}_mbps"), json!(speed)),
            None => o.insert(key.into(), json!(need(p, key)?)),
        };
    }
    put(o, "obfs", text(p, "obfs"));
    hop(p, o);
    Ok(())
}

fn hysteria2(p: &Value, o: &mut Map<String, Value>) -> Convert<()> {
    o.insert("password".into(), json!(need(p, "password")?));
    hop(p, o);
    put(o, "up_mbps", mbps(p, "up"));
    put(o, "down_mbps", mbps(p, "down"));
    if let Some(kind) = text(p, "obfs") {
        o.insert("obfs".into(), json!({ "type": kind, "password": need(p, "obfs-password")? }));
    }
    Ok(())
}

/// Goes from port to port, when it has several.
fn hop(p: &Value, o: &mut Map<String, Value>) {
    if let Some(ports) = text(p, "ports") {
        let ranges: Vec<String> = ports
            .split([',', '/'])
            .map(|r| r.trim())
            .map(|r| if r.contains('-') { r.replace('-', ":") } else { format!("{r}:{r}") })
            .collect();
        o.shift_remove("server_port");
        o.insert("server_ports".into(), json!(ranges));
        // `30`, or `15-30` for a time between these that changes.
        let interval = text(p, "hop-interval").unwrap_or_default();
        let (least, most) = interval.split_once('-').unwrap_or((&interval, ""));
        let (least, most) = (least.trim().parse::<u64>().ok(), most.trim().parse::<u64>().ok());
        put(o, "hop_interval", least.map(|s| format!("{s}s")));
        // The older protocol has no such thing.
        let most = most.filter(|_| o["type"] == "hysteria2" && least.is_some() && least < most);
        put(o, "hop_interval_max", most.map(|s| format!("{s}s")));
    }
}

fn tuic(p: &Value, o: &mut Map<String, Value>) -> Convert<()> {
    if text(p, "token").is_some() {
        return Err(tr!("不支持 TUIC v4", "TUIC v4 is not supported"));
    }
    o.insert("uuid".into(), json!(need(p, "uuid")?));
    put(o, "password", text(p, "password"));
    put(o, "congestion_control", text(p, "congestion-controller"));
    put(o, "udp_relay_mode", text(p, "udp-relay-mode"));
    put(o, "zero_rtt_handshake", flag(p, "reduce-rtt").then_some(true));
    put(o, "heartbeat", number(p, "heartbeat-interval").map(|ms| format!("{ms}ms")));
    Ok(())
}

fn tls(p: &Value, protocol: &str) -> Convert<Option<Value>> {
    let always = matches!(protocol, "trojan" | "hysteria" | "hysteria2" | "tuic" | "anytls" | "naive" | SHADOW_TLS);
    // The kernel has none for it, and would send the password without.
    if protocol == "socks5" && flag(p, "tls") {
        return Err(tr!("不支持 SOCKS5 over TLS", "SOCKS5 over TLS is not supported"));
    }
    if matches!(protocol, "ss" | "socks5" | "snell") || !(always || flag(p, "tls")) {
        return Ok(None);
    }
    // Dropping either of these silently would weaken the connection the provider asked for.
    if text(p, "fingerprint").is_some() {
        return Err(tr!("暂不支持证书指纹校验", "certificate fingerprints are not supported yet"));
    }
    if flag(&p["ech-opts"], "enable") {
        return Err(tr!("暂不支持 ECH", "ECH is not supported yet"));
    }
    if text(p, "ca").is_some() {
        return Err(tr!("不支持读取本机的证书文件", "certificate files of this Mac are not supported"));
    }
    let mut t = Map::new();
    t.insert("enabled".into(), json!(true));
    put(&mut t, "certificate", text(p, "ca-str").or_else(|| text(p, "ca_str")));
    // Other clients take the name from there too: the server alone is often a mere address.
    let is_websocket = text(p, "network").as_deref() == Some("ws");
    let is_behind_host = matches!(protocol, "vmess" | "vless") && is_websocket;
    let host = || header(&p["ws-opts"], "Host").filter(|_| is_behind_host);
    put(&mut t, "server_name", text(p, "sni").or_else(|| text(p, "servername")).or_else(host));
    put(&mut t, "insecure", flag(p, "skip-cert-verify").then_some(true));
    put(&mut t, "disable_sni", flag(p, "disable-sni").then_some(true));
    // Its own way to look like a browser leaves no choice in the rest.
    if protocol == "naive" {
        return Ok(Some(Value::Object(t)));
    }
    // WebSocket begins in HTTP/1.1, which the kernel asks for by itself. Some panels name `h2` first all the same, and
    // a server that takes it understands nothing of what follows.
    let alpn = p.get("alpn").filter(|a| !is_websocket && a.as_array().is_some_and(|a| !a.is_empty())).cloned();
    // Other clients ask a TUIC server for this one, and it refuses who asks for none.
    put(&mut t, "alpn", alpn.or_else(|| (protocol == "tuic").then(|| json!(["h3"]))));

    let reality = &p["reality-opts"];
    let mut utls = text(p, "client-fingerprint").filter(|f| f != "none");
    if let Some(key) = text(reality, "public-key") {
        let short_id = text(reality, "short-id").unwrap_or_default();
        t.insert("reality".into(), json!({ "enabled": true, "public_key": key, "short_id": short_id }));
        utls = utls.or(Some("chrome".into()));
    }
    // uTLS does not apply to QUIC.
    if !matches!(protocol, "hysteria" | "hysteria2" | "tuic") {
        put(&mut t, "utls", utls.map(|f| json!({ "enabled": true, "fingerprint": f })));
    }
    Ok(Some(Value::Object(t)))
}

fn transport(p: &Value) -> Convert<Option<Value>> {
    let network = text(p, "network").unwrap_or("tcp".into());
    let mut t = Map::new();
    match network.as_str() {
        "tcp" => return Ok(None),
        "ws" => {
            let opts = &p["ws-opts"];
            let (path, early_data) = split_early_data(&text(opts, "path").unwrap_or("/".into()));
            if flag(opts, "v2ray-http-upgrade") {
                t.insert("type".into(), json!("httpupgrade"));
                put(&mut t, "host", header(opts, "Host"));
                t.insert("path".into(), json!(path));
            } else {
                t.insert("type".into(), json!("ws"));
                t.insert("path".into(), json!(path));
                put(&mut t, "headers", opts.get("headers").filter(|h| h.is_object()).cloned());
                if let Some(size) = number(opts, "max-early-data").or(early_data) {
                    let name = text(opts, "early-data-header-name").unwrap_or("Sec-WebSocket-Protocol".into());
                    t.insert("max_early_data".into(), json!(size));
                    t.insert("early_data_header_name".into(), json!(name));
                }
            }
        }
        "grpc" => {
            t.insert("type".into(), json!("grpc"));
            put(&mut t, "service_name", text(&p["grpc-opts"], "grpc-service-name"));
        }
        "h2" | "http" => {
            let opts = &p[if network == "h2" { "h2-opts" } else { "http-opts" }];
            t.insert("type".into(), json!("http"));
            put(&mut t, "host", opts.get("host").cloned().or_else(|| header(opts, "Host").map(Value::from)));
            put(&mut t, "path", text(opts, "path").or_else(|| text(&opts["path"], 0)));
        }
        other => return Err(tr!("不支持 {other} 传输", "the transport {other} is not supported")),
    }
    Ok(Some(Value::Object(t)))
}

/// `/path?ed=2048` is how providers write WebSocket early data.
fn split_early_data(path: &str) -> (String, Option<u64>) {
    let Some((base, query)) = path.split_once('?') else { return (path.into(), None) };
    let (ed, rest): (Vec<&str>, Vec<&str>) = query.split('&').partition(|q| q.starts_with("ed="));
    let size = ed.first().and_then(|q| q[3..].parse().ok());
    if size.is_none() {
        return (path.into(), None);
    }
    (if rest.is_empty() { base.into() } else { format!("{base}?{}", rest.join("&")) }, size)
}

fn multiplex(p: &Value) -> Option<Value> {
    let smux = p.get("smux").filter(|s| flag(s, "enabled"))?;
    let mut m = Map::new();
    m.insert("enabled".into(), json!(true));
    put(&mut m, "protocol", text(smux, "protocol"));
    put(&mut m, "max_connections", number(smux, "max-connections"));
    put(&mut m, "min_streams", number(smux, "min-streams"));
    put(&mut m, "max_streams", number(smux, "max-streams"));
    put(&mut m, "padding", flag(smux, "padding").then_some(true));
    Some(Value::Object(m))
}

fn put<T: Into<Value>>(map: &mut Map<String, Value>, key: &str, value: Option<T>) {
    if let Some(value) = value {
        map.insert(key.into(), value.into());
    }
}

/// YAML leaves unquoted passwords and ids as numbers, so scalars are read as text. Empty is absent.
fn text(v: &Value, key: impl serde_json::value::Index) -> Option<String> {
    match v.get(key)? {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn need(v: &Value, key: &str) -> Convert<String> {
    text(v, key).ok_or_else(|| tr!("缺少 {key}", "{key} is missing"))
}

fn number(v: &Value, key: &str) -> Option<u64> {
    let v = v.get(key)?;
    v.as_u64().or_else(|| v.as_str()?.trim().parse().ok())
}

fn flag(v: &Value, key: &str) -> bool {
    v.get(key).is_some_and(|f| f.as_bool() == Some(true) || f.as_str() == Some("true"))
}

fn seconds(v: &Value, key: &str) -> Option<String> {
    number(v, key).map(|s| format!("{s}s"))
}

/// `30`, `"30"` and `"30 Mbps"`.
fn mbps(v: &Value, key: &str) -> Option<u64> {
    number(v, key).or_else(|| text(v, key)?.to_lowercase().strip_suffix("mbps")?.trim().parse().ok())
}

fn header(opts: &Value, name: &str) -> Option<String> {
    let (_, value) = opts["headers"].as_object()?.iter().find(|(k, _)| k.eq_ignore_ascii_case(name))?;
    value.as_str().or_else(|| value.get(0)?.as_str()).map(str::to_owned)
}
