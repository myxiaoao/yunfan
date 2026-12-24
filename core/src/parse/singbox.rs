use super::Node;
use serde_json::Value;

/// Only proxy protocols are taken from a subscription. Groups are the user's own, and types such
/// as `tor` can start local programs, which a remote file must not do in a privileged kernel.
const PROTOCOLS: &[&str] = &[
    "anytls",
    "http",
    "hysteria",
    "hysteria2",
    "naive",
    "shadowsocks",
    "shadowtls",
    "snell",
    "socks",
    "trojan",
    "tuic",
    "vless",
    "vmess",
];

pub fn parse(doc: &Value) -> Vec<Node> {
    let outbounds = doc["outbounds"].as_array().map(Vec::as_slice).unwrap_or_default();
    outbounds
        .iter()
        .filter_map(|o| {
            let protocol = o["type"].as_str().filter(|t| PROTOCOLS.contains(t))?;
            let mut outbound = o.clone();
            outbound.as_object_mut()?.shift_remove("tag");
            Some(Node {
                name: o["tag"].as_str().unwrap_or(protocol).to_owned(),
                protocol: protocol.to_owned(),
                outbound: if o.get("detour").is_some() { Err("暂不支持链式代理".into()) } else { Ok(outbound) },
            })
        })
        .collect()
}
