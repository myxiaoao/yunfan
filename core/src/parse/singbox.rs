use super::Node;
use crate::tr;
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

/// The key of something this Mac has a file for, as `certificate_path`. The kernel may run as root, and says
/// what is in a file that it cannot use.
fn file_key(value: &Value) -> Option<&str> {
    match value {
        Value::Object(all) => {
            let own = all.keys().find(|k| k.ends_with("_path"));
            own.map(String::as_str).or_else(|| all.values().find_map(file_key))
        }
        Value::Array(all) => all.iter().find_map(file_key),
        _ => None,
    }
}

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
                outbound: if o.get("detour").is_some() {
                    Err(tr!("暂不支持链式代理", "proxy chains are not supported yet"))
                } else if let Some(key) = file_key(o) {
                    Err(tr!(
                        "不支持读取本机文件的节点（{key}）",
                        "nodes that read files of this Mac are not supported ({key})"
                    ))
                } else {
                    Ok(outbound)
                },
            })
        })
        .collect()
}
