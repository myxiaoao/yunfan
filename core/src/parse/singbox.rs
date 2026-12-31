use super::Node;
use crate::chain;
use crate::config::SHADOW_TLS;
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

/// What a config has besides nodes.
const OTHERS: [&str; 5] = ["block", "direct", "dns", "selector", "urltest"];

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

/// An option of a plugin that can do more than say how the traffic looks: some name a file.
fn unknown_option(outbound: &Value) -> Option<&str> {
    const KNOWN: [&str; 7] = ["obfs", "obfs-host", "mode", "host", "path", "tls", "mux"];
    let options = outbound["plugin_opts"].as_str()?;
    // A backslash would hide where an option ends.
    if options.contains('\\') {
        return Some(options);
    }
    let mut keys = options.split(';').map(|o| o.split('=').next().unwrap_or_default().trim());
    keys.find(|key| !key.is_empty() && !KNOWN.contains(key))
}

/// Why the kernel is not to have a node that somebody else made, though it would take it.
pub(crate) fn refusal(outbound: &Value) -> Option<String> {
    if !outbound["type"].as_str().is_some_and(|t| PROTOCOLS.contains(&t)) {
        return Some(tr!("不支持 {} 协议", "the protocol {} is not supported", outbound["type"]));
    }
    if let Some(key) = file_key(outbound) {
        return Some(tr!(
            "不支持读取本机文件的节点（{key}）",
            "nodes that read files of this Mac are not supported ({key})"
        ));
    }
    // The app takes this one apart itself.
    if outbound.get(SHADOW_TLS).is_some_and(|hull| !hull.is_object()) {
        return Some(tr!("ShadowTLS 的设置无效", "invalid settings of ShadowTLS"));
    }
    let option = unknown_option(outbound)?;
    Some(tr!("不支持插件参数 {option}", "the plugin option {option} is not supported"))
}

pub fn parse(doc: &Value) -> Vec<Node> {
    // WireGuard has a place of its own there.
    let outbounds = ["outbounds", "endpoints"].into_iter().filter_map(|key| doc[key].as_array()).flatten();
    let mut nodes: Vec<Node> = outbounds
        .filter_map(|o| {
            let protocol = o["type"].as_str().filter(|t| !OTHERS.contains(t))?;
            let mut outbound = o.clone();
            outbound.as_object_mut()?.shift_remove("tag");
            Some(Node {
                name: o["tag"].as_str().unwrap_or(protocol).to_owned(),
                protocol: protocol.to_owned(),
                outbound: refusal(o).map_or(Ok(outbound), Err),
            })
        })
        .collect();
    chain::join(&mut nodes);
    nodes
}
