//! The relays of Tailscale, by the regions they are in. Devices come to this Mac through those of one region. From
//! sing-box 1.15 on, that has to be named for a way of its own to them.

use crate::delay::{self, TestEntry};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Duration;

const MAP: &str = "https://controlplane.tailscale.com/derpmap/default";
const TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Map {
    regions: BTreeMap<String, Region>,
}

#[derive(Deserialize)]
struct Region {
    #[serde(rename = "RegionID")]
    id: u32,
    #[serde(rename = "Nodes", default)]
    nodes: Vec<Node>,
}

#[derive(Deserialize)]
struct Node {
    #[serde(rename = "HostName")]
    host: String,
}

/// The region that answers first through the node at `index` of the config in use; `None` when none does.
pub fn nearest(entry: &TestEntry, index: usize) -> Option<u32> {
    let agent = delay::agent(entry, &delay::user(index), TIMEOUT)?;
    let hosts = read(&agent.get(MAP).call().ok()?.body_mut().read_to_string().ok()?);
    let urls: Vec<String> = hosts.iter().map(|(_, host)| format!("https://{host}/derp/latency-check")).collect();
    let delays = Mutex::new(vec![]);
    let all: Vec<usize> = (0..urls.len()).collect();
    delay::for_each(all.len(), &all, |i| {
        if let Some(delay) = delay::measure(entry, &delay::user(index), &urls[i]) {
            delays.lock().unwrap().push((delay, hosts[i].0));
        }
    });
    delays.into_inner().unwrap().into_iter().min().map(|(_, id)| id)
}

/// Each region with one of its relays.
fn read(text: &str) -> Vec<(u32, String)> {
    let Ok(map) = serde_json::from_str::<Map>(text) else { return vec![] };
    let one = |region: Region| Some((region.id, region.nodes.into_iter().next()?.host));
    map.regions.into_values().filter_map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_where_the_relays_are() {
        let text = r#"{ "Regions": {
            "20": { "RegionID": 20, "RegionCode": "hkg", "Nodes": [{ "Name": "20b", "HostName": "a.example" }, { "HostName": "b.example" }] },
            "99": { "RegionID": 99, "RegionCode": "none" }
        } }"#;
        assert_eq!(read(text), [(20, "a.example".to_owned())]);
        assert!(read("<html>").is_empty());
    }
}
