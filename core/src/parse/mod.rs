//! Turns a subscription body of any supported format into nodes.

mod clash;
mod link;
pub mod notice;
mod singbox;

use crate::subscription::Extras;
use crate::tr;
use anyhow::{Result, bail};
use base64::Engine;
use base64::alphabet;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use fancy_regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::borrow::Cow;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Node {
    pub name: String,
    pub protocol: String,
    /// The sing-box outbound (without its tag), or why the node cannot be used.
    pub outbound: std::result::Result<Value, String>,
}

/// The nodes of a Clash config that is read already.
pub(crate) use clash::{node as clash_node, parse as clash_nodes};
pub(crate) use singbox::refusal;

pub fn parse(body: &str) -> Result<Vec<Node>> {
    let body = body.trim_start_matches('\u{feff}').trim();
    let nodes = if body.starts_with('{') {
        let doc: Value = serde_json::from_str(body)?;
        if doc.get("outbounds").is_some() { singbox::parse(&doc) } else { clash::parse(&doc) }
    } else if body.lines().any(|l| l.starts_with("proxies:")) {
        clash::parse(&yaml(body)?)
    } else if body.contains("://") && !body.starts_with('<') {
        link::parse(body)
    } else if let Some(text) = decode_base64(body).filter(|t| t.contains("://")) {
        link::parse(&text)
    } else {
        bail!(tr!("无法识别的订阅格式", "Unknown subscription format"));
    };
    if nodes.is_empty() {
        bail!(tr!("订阅中没有节点", "The subscription has no nodes"));
    }
    Ok(nodes)
}

/// Reads a Clash config. Many providers leave passwords and ids without quotes, and as numbers
/// `0e123456` would be zero and `1.10` lose its end, so those get quotes first.
pub(crate) fn yaml(text: &str) -> Result<Value> {
    let number =
        Regex::new(r#"((?:password|short-id|username)"?\s*:[ \t]+)([-+.]?\d[\w.+-]*)(?=[ \t]*(?:[,}\r\n]|[ \t]#|$))"#)?;
    // One too long for the pattern stays as it is.
    let quoted = number.try_replacen(text, 0, r#"$1"$2""#).unwrap_or(Cow::Borrowed(text));
    // The words can also stand in the middle of a text that has quotes of its own.
    let mut doc: serde_yaml_ng::Value = serde_yaml_ng::from_str(&quoted).or_else(|_| serde_yaml_ng::from_str(text))?;
    doc.apply_merge()?;
    Ok(serde_json::to_value(doc)?)
}

/// How much of a Clash config is not nodes. Other bodies have nothing the app could bring in.
pub fn extras(body: &str) -> Extras {
    if !body.lines().any(|l| l.starts_with("rules:") || l.starts_with("proxy-groups:")) {
        return Extras::default();
    }
    let doc: serde_yaml_ng::Value = serde_yaml_ng::from_str(body).unwrap_or_default();
    let count = |key: &str| doc.get(key).and_then(|v| v.as_sequence()).map_or(0, Vec::len);
    Extras { rules: count("rules"), groups: count("proxy-groups") }
}

/// Accepts both alphabets, with or without padding, and wrapped lines.
fn decode_base64(text: &str) -> Option<String> {
    let text: String = text
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            '-' => '+',
            '_' => '/',
            c => c,
        })
        .collect();
    let config = GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent);
    let bytes = GeneralPurpose::new(&alphabet::STANDARD, config).decode(text).ok()?;
    String::from_utf8(bytes).ok()
}
