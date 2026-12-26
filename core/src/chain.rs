//! Nodes made of two others: the traffic goes in by the one, and comes out of the other.
//!
//! Among the nodes put in by hand, one is `{"type": "chain", "entry": .., "landing": ..}` with the tags of both,
//! so it follows them when their subscriptions change. The kernel gets a copy of the landing that is reached
//! through the entry.
//!
//! A subscription can have such nodes too. Those are whole outbounds whose `detour` names another node of the
//! same subscription, without the name of that.

use crate::config;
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

/// Takes out those of a list that name an entry which is no usable node of it, such as a group.
pub(crate) fn join(nodes: &mut [Node]) {
    let usable: Vec<(String, bool)> = nodes
        .iter()
        .filter_map(|n| Some((n.name.clone(), n.outbound.as_ref().ok()?.get("detour").is_some())))
        .collect();
    for node in nodes {
        let Some(entry) = node.outbound.as_ref().ok().and_then(|o| o["detour"].as_str()) else { continue };
        let reason = match usable.iter().find(|(name, _)| name == entry) {
            Some((_, false)) => continue,
            Some((_, true)) => is_chain(entry),
            None => tr!(
                "链式代理的入口「{entry}」不是其中可用的节点",
                "its entry “{entry}” is not one of the usable nodes here"
            ),
        };
        node.outbound = Err(reason);
    }
}

/// The tag of the entry that a node of this subscription names itself.
pub fn own_entry(outbound: &Value, subscription: &str) -> Option<String> {
    Some(config::tag_prefix(subscription) + outbound["detour"].as_str()?)
}

/// What a chain, of either kind, is for the kernel among the usable `nodes`; `None` for any other node.
pub(crate) fn resolve(nodes: &HashMap<String, Value>, outbound: &Value) -> Option<Result<Value, String>> {
    if let Some((entry, landing)) = ends(outbound) {
        return Some(link(nodes, &entry, &landing));
    }
    let entry = outbound["detour"].as_str()?;
    Some(plain(nodes, entry).map(|_| outbound.clone()))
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
    plain(nodes, entry)?;
    let mut outbound = plain(nodes, landing)?.clone();
    if entry == landing {
        return Err(tr!("入口和落地不能是同一个节点", "The entry and the landing cannot be the same node"));
    }
    outbound["detour"] = json!(entry);
    Ok(outbound)
}

/// The usable node with this tag, when it is no chain.
fn plain<'a>(nodes: &'a HashMap<String, Value>, tag: &str) -> Result<&'a Value, String> {
    let node = nodes.get(tag).ok_or_else(|| tr!("「{tag}」不可用", "“{tag}” is not available"))?;
    // One through another could lead back to itself.
    let is_plain = ends(node).is_none() && node.get("detour").is_none();
    is_plain.then_some(node).ok_or_else(|| is_chain(tag))
}

fn is_chain(tag: &str) -> String {
    tr!("「{tag}」本身就是链式节点", "“{tag}” is a chain itself")
}
