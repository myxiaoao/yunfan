//! The running kernel's Clash API.

use anyhow::{Context, Result, bail};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;
use std::time::{Duration, Instant};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Debug, Clone)]
pub struct Api {
    pub port: u16,
    pub secret: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Snapshot {
    pub upload_total: u64,
    pub download_total: u64,
    /// Oldest first.
    pub connections: Vec<Connection>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Connection {
    pub id: String,
    pub host: String,
    pub process: String,
    pub node: String,
    pub rule: String,
    pub upload: u64,
    pub download: u64,
    /// Bytes per second since the previous snapshot.
    pub upload_rate: u64,
    pub download_rate: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawSnapshot {
    upload_total: u64,
    download_total: u64,
    connections: Option<Vec<RawConnection>>,
}

#[derive(Deserialize)]
struct RawConnection {
    id: String,
    metadata: Metadata,
    upload: u64,
    download: u64,
    start: String,
    chains: Vec<String>,
    rule: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Metadata {
    #[serde(default)]
    host: String,
    #[serde(default, rename = "destinationIP")]
    destination_ip: String,
    #[serde(default)]
    destination_port: String,
    #[serde(default)]
    process_path: String,
}

/// How long one node may take in a delay test.
const TEST_TIMEOUT: Duration = Duration::from_secs(5);
const TEST_URL: &str = "https://www.gstatic.com/generate_204";

/// A policy group, in the order of the config.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub name: String,
    /// Whether the user chooses the member; the kernel does in the others.
    pub selectable: bool,
    pub now: String,
    pub members: Vec<Member>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Member {
    pub name: String,
    /// Milliseconds in the last test, of the node behind it when it is a group.
    pub delay: Option<u32>,
}

#[derive(Deserialize)]
struct RawGroups {
    proxies: Vec<RawProxy>,
}

#[derive(Deserialize)]
struct RawProxies {
    proxies: HashMap<String, RawProxy>,
}

#[derive(Deserialize)]
struct RawProxy {
    #[serde(default)]
    name: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    now: String,
    #[serde(default)]
    all: Vec<String>,
    #[serde(default)]
    history: Vec<RawDelay>,
}

#[derive(Deserialize)]
struct RawDelay {
    delay: u32,
}

impl Api {
    fn agent(timeout: Duration) -> ureq::Agent {
        // The kernel is local: a proxy from the environment must not get between.
        ureq::Agent::config_builder().proxy(None).timeout_global(Some(timeout)).build().into()
    }

    fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.port)
    }

    fn token(&self) -> String {
        format!("Bearer {}", self.secret)
    }

    fn get(&self, path: &str, timeout: Duration) -> Result<String> {
        let mut response = Self::agent(timeout).get(self.url(path)).header("Authorization", self.token()).call()?;
        Ok(response.body_mut().read_to_string()?)
    }

    pub fn is_ready(&self) -> bool {
        self.get("/version", REQUEST_TIMEOUT).is_ok()
    }

    pub fn groups(&self) -> Result<Vec<Group>> {
        let groups: RawGroups = serde_json::from_str(&self.get("/group", REQUEST_TIMEOUT)?)?;
        let proxies: RawProxies = serde_json::from_str(&self.get("/proxies", REQUEST_TIMEOUT)?)?;
        let delay = |p: &RawProxy| p.history.last().map(|h| h.delay).filter(|d| *d > 0);
        // Groups from `/group` win: `/proxies` puts one of its own in place of "GLOBAL".
        let mut delays: HashMap<&str, Option<u32>> = proxies.proxies.iter().map(|(n, p)| (n.as_str(), delay(p))).collect();
        delays.extend(groups.proxies.iter().map(|g| (g.name.as_str(), delay(g))));
        let member = |name: &String| Member { name: name.clone(), delay: delays.get(name.as_str()).copied().flatten() };
        Ok(groups
            .proxies
            .iter()
            .map(|g| Group {
                name: g.name.clone(),
                selectable: g.kind == "Selector",
                now: g.now.clone(),
                members: g.all.iter().map(member).collect(),
            })
            .collect())
    }

    pub fn select(&self, group: &str, member: &str) -> Result<()> {
        let path = format!("/proxies/{}", encode(group));
        let body = json!({ "name": member }).to_string();
        Self::agent(REQUEST_TIMEOUT)
            .put(self.url(&path))
            .header("Authorization", self.token())
            .send(body)
            .context("切换失败")?;
        Ok(())
    }

    /// Closes one connection, or all.
    pub fn close(&self, id: Option<&str>) -> Result<()> {
        let path = id.map_or("/connections".into(), |id| format!("/connections/{}", encode(id)));
        let request = Self::agent(REQUEST_TIMEOUT).delete(self.url(&path)).header("Authorization", self.token());
        request.call().context("断开失败")?;
        Ok(())
    }

    /// Tests every member of a group; the results show in [`Api::groups`].
    pub fn test(&self, group: &str) -> Result<()> {
        let path = format!("/group/{}/delay?timeout={}&url={}", encode(group), TEST_TIMEOUT.as_millis(), encode(TEST_URL));
        if self.get(&path, TEST_TIMEOUT + REQUEST_TIMEOUT).is_err() {
            bail!("测速失败");
        }
        Ok(())
    }
}

fn encode(text: &str) -> String {
    utf8_percent_encode(text, NON_ALPHANUMERIC).to_string()
}

/// Reads snapshots and works out the rates between them.
pub struct Monitor {
    api: Api,
    previous: HashMap<String, (u64, u64)>,
    at: Instant,
}

impl Monitor {
    pub fn new(api: Api) -> Self {
        Self { api, previous: HashMap::new(), at: Instant::now() }
    }

    pub fn poll(&mut self) -> Result<Snapshot> {
        let raw = serde_json::from_str(&self.api.get("/connections", REQUEST_TIMEOUT)?)?;
        let elapsed = self.at.elapsed();
        self.at = Instant::now();
        Ok(self.advance(raw, elapsed))
    }

    fn advance(&mut self, raw: RawSnapshot, elapsed: Duration) -> Snapshot {
        let mut raw_connections = raw.connections.unwrap_or_default();
        raw_connections.sort_by(|a, b| (&a.start, &a.id).cmp(&(&b.start, &b.id)));
        let rate = |now: u64, before: u64| (now.saturating_sub(before) as f64 / elapsed.as_secs_f64().max(0.001)) as u64;
        let mut current = HashMap::with_capacity(raw_connections.len());
        let connections = raw_connections
            .into_iter()
            .map(|c| {
                let (up, down) = self.previous.get(&c.id).copied().unwrap_or((c.upload, c.download));
                current.insert(c.id.clone(), (c.upload, c.download));
                let host = if c.metadata.host.is_empty() { c.metadata.destination_ip } else { c.metadata.host };
                Connection {
                    host: format!("{host}:{}", c.metadata.destination_port),
                    process: process_name(&c.metadata.process_path).to_owned(),
                    node: c.chains.into_iter().next().unwrap_or_default(),
                    rule: c.rule,
                    upload_rate: rate(c.upload, up),
                    download_rate: rate(c.download, down),
                    upload: c.upload,
                    download: c.download,
                    id: c.id,
                }
            })
            .collect();
        self.previous = current;
        Snapshot { upload_total: raw.upload_total, download_total: raw.download_total, connections }
    }
}

/// The kernel writes `/path/to/name (user)`.
fn process_name(path: &str) -> &str {
    let path = path.rsplit_once(" (").map_or(path, |(path, _)| path);
    path.rsplit('/').next().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(connections: &str) -> RawSnapshot {
        serde_json::from_str(&format!(r#"{{"uploadTotal":1,"downloadTotal":2,"connections":{connections}}}"#)).unwrap()
    }

    fn connection(id: &str, start: &str, download: u64) -> String {
        format!(
            r#"{{"id":"{id}","start":"{start}","upload":0,"download":{download},"chains":["n","G"],"rule":"r",
                "metadata":{{"host":"","destinationIP":"1.2.3.4","destinationPort":"443","processPath":"/a/b c (Renderer) (me)"}}}}"#
        )
    }

    #[test]
    fn rates_and_order() {
        let mut monitor = Monitor::new(Api { port: 0, secret: String::new() });
        let second = Duration::from_secs(2);
        assert!(monitor.advance(raw("null"), second).connections.is_empty());
        let first = monitor.advance(raw(&format!("[{}]", connection("b", "2", 1000))), second);
        assert_eq!(first.connections[0].download_rate, 0);
        assert_eq!(first.connections[0].host, "1.2.3.4:443");
        assert_eq!(first.connections[0].process, "b c (Renderer)");
        let both = format!("[{},{}]", connection("b", "2", 5000), connection("a", "1", 9));
        let next = monitor.advance(raw(&both), second);
        assert_eq!(next.connections.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!(next.connections[1].download_rate, 2000);
    }
}
