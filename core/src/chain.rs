//! Nodes made of two others: the traffic goes in by the one, and comes out of the other.
//!
//! Among the nodes put in by hand, one is `{"type": "chain", "entry": .., "landing": ..}` with the tags of both,
//! so it follows them when their subscriptions change. The kernel gets a copy of the landing that is reached
//! through the entry.

use crate::parse::Node;
use crate::tr;
use serde_json::{Value, json};
use std::collections::HashMap;

pub const PROTOCOL: &str = "chain";

pub fn node(name: &str, entry: &str, landing: &str) -> Node {
    let outbound = json!({ "type": PROTOCOL, "entry": entry, "landing": landing });
    Node { name: name.into(), protocol: PROTOCOL.into(), outbound: Ok(outbound) }
}

/// The entry and the landing of a chain; `None` for any other node.
pub fn ends(outbound: &Value) -> Option<(String, String)> {
    let end = |key: &str| Some(outbound[key].as_str()?.to_owned());
    (outbound["type"] == PROTOCOL).then(|| Some((end("entry")?, end("landing")?)))?
}

/// Lets a chain go on with nodes whose subscription has another name.
pub(crate) fn rename(outbound: &mut Value, old: &str, new: &str) {
    let ends: &[&str] = if outbound["type"] == PROTOCOL { &["entry", "landing"] } else { &[] };
    for key in ends {
        if let Some(rest) = outbound[key].as_str().and_then(|tag| tag.strip_prefix(old)) {
            outbound[key] = json!(format!("{new}{rest}"));
        }
    }
}

/// The outbound of a chain among the usable `nodes`, or why there is none.
pub(crate) fn link(nodes: &HashMap<String, Value>, entry: &str, landing: &str) -> Result<Value, String> {
    let find = |tag: &str| {
        let node = nodes.get(tag).ok_or_else(|| tr!("「{tag}」不可用", "“{tag}” is not available"))?;
        // One through another could lead back to itself.
        let is_plain = ends(node).is_none() && node.get("detour").is_none();
        is_plain.then_some(node).ok_or_else(|| tr!("「{tag}」本身就是链式节点", "“{tag}” is a chain itself"))
    };
    find(entry)?;
    let mut outbound = find(landing)?.clone();
    if entry == landing {
        return Err(tr!("入口和落地不能是同一个节点", "The entry and the landing cannot be the same node"));
    }
    outbound["detour"] = json!(entry);
    Ok(outbound)
}
