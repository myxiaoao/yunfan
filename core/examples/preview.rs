//! Prints what a set of subscriptions gives, without credentials.
//!
//! `SING_BOX=… cargo run --example preview -- name=url-or-file …`
//! `TEMPLATE=path` takes a template of your own.
//! With `OUT=path` the config, and with `STORE=path` the subscriptions, are kept there. Both hold
//! credentials.

use core_lib::{kernel, parse, subscription};
use serde_json::json;

fn main() -> anyhow::Result<()> {
    let mut store = subscription::Store::default();
    for arg in std::env::args().skip(1) {
        let (name, source) = arg.split_once('=').expect("name=source");
        let remote = source.starts_with("http");
        let sub = store.add(name, if remote { source } else { "https://local.invalid" })?;
        sub.apply(if remote {
            subscription::fetch(source)
        } else {
            parse::parse(&std::fs::read_to_string(source)?).map(|nodes| subscription::Fetched { nodes, usage: None })
        });
        println!("{name}: {} nodes, usage {:?}, error {:?}", sub.nodes.len(), sub.usage, sub.error);
        for n in &sub.nodes {
            println!("  {} [{}] {}", n.name, n.protocol, n.outbound.as_ref().err().map_or("ok", |e| e));
        }
    }
    if let Ok(path) = std::env::var("STORE") {
        store.save(path.as_ref())?;
    }
    let template = json!({
        "outbounds": [
            { "type": "direct", "tag": "DIRECT" },
            { "type": "selector", "tag": "PROXY", "outbounds": ["AUTO"], "nodes": {} },
            { "type": "urltest", "tag": "AUTO", "nodes": {} },
        ],
        "route": { "final": "PROXY" },
    });
    let template = match std::env::var("TEMPLATE") {
        Ok(path) => serde_json::from_slice(&std::fs::read(path)?)?,
        Err(_) => template,
    };
    let dir = tempfile::tempdir()?;
    let binary = std::env::var("SING_BOX")?;
    let path = std::env::var("OUT").map_or_else(|_| dir.path().join("config.json"), Into::into);
    let (built, skipped) = kernel::write_config(binary.as_ref(), &template, &store.subscriptions, None, &path)?;
    println!("merged: {} nodes, skipped {skipped:?}", built.nodes.len());
    Ok(())
}
