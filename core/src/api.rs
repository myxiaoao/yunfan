//! The running kernel's Clash API.

use crate::config::TEST_INBOUND;
use crate::tr;
use crate::traffic::Moved;
use anyhow::{Context, Result};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(3);
/// For what takes the kernel a while: a test of nodes, or following its log.
const LONG_TIMEOUT: Duration = Duration::from_secs(8);
/// How long the kernel waits for a node in its own test, in milliseconds.
const NODE_TIMEOUT_MS: u32 = 5000;

#[derive(Debug, Clone)]
pub struct Api {
    pub port: u16,
    pub secret: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Snapshot {
    pub upload_total: u64,
    pub download_total: u64,
    /// Bytes per second since the previous snapshot, connections that ended included.
    pub upload_rate: u64,
    pub download_rate: u64,
    /// Oldest first.
    pub connections: Vec<Connection>,
    /// Those that ended since the previous snapshot, as it had them.
    pub ended: Vec<Connection>,
    /// Since the previous snapshot.
    pub moved: Moved,
    /// The same by node and program. Connections too short to be seen are only in `moved`.
    pub moved_by: Vec<(String, String, Moved)>,
    /// The same by the address it came from.
    pub moved_from: Vec<(String, Moved)>,
    /// The same by the host it went to, and the node.
    pub moved_to: Vec<(String, String, Moved)>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Connection {
    pub id: String,
    pub host: String,
    pub process: String,
    pub process_path: String,
    /// The app that the program is in, as `A.app`, or empty.
    pub app: String,
    /// The node first, then the groups that led to it.
    pub chain: Vec<String>,
    pub rule: String,
    /// As the kernel writes it, in RFC 3339.
    pub start: String,
    pub source: String,
    /// The address behind `host`, when the kernel resolved one.
    pub address: String,
    pub network: String,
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
    #[serde(default, rename = "sourceIP")]
    source_ip: String,
    #[serde(default)]
    source_port: String,
    #[serde(default)]
    network: String,
}

impl Metadata {
    /// Where it goes, by its name when the kernel knows one.
    fn target(&self) -> &str {
        if self.host.is_empty() { &self.destination_ip } else { &self.host }
    }
}

/// A policy group, in the order of the config.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub name: String,
    /// Whether the user chooses the member; the kernel does in the others.
    pub selectable: bool,
    pub now: String,
    pub members: Vec<String>,
}

/// The way traffic for `name` goes: groups may hold groups, and a node ends it.
pub fn path<'a>(groups: &'a [Group], name: &'a str) -> Vec<&'a str> {
    let mut path = vec![name];
    // Groups cannot form a loop, as the kernel refuses one; the bound only makes that plain.
    for _ in 0..groups.len() {
        match groups.iter().find(|g| g.name == path[path.len() - 1]) {
            Some(group) => path.push(&group.now),
            None => break,
        }
    }
    path
}

/// The node traffic for `name` uses in the end.
pub fn node_behind<'a>(groups: &'a [Group], name: &'a str) -> &'a str {
    path(groups, name).pop().unwrap_or(name)
}

#[derive(Deserialize)]
struct RawConfig {
    mode: String,
}

#[derive(Deserialize)]
struct RawGroups {
    proxies: Vec<RawProxy>,
}

#[derive(Deserialize)]
struct RawProxy {
    name: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    now: String,
    #[serde(default)]
    all: Vec<String>,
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
        self.get_by(&Self::agent(timeout), path)
    }

    /// The same over a connection that stays open, for what is asked again and again.
    fn get_often(&self, path: &str) -> Result<String> {
        static AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| Api::agent(REQUEST_TIMEOUT));
        self.get_by(&AGENT, path)
    }

    fn get_by(&self, agent: &ureq::Agent, path: &str) -> Result<String> {
        let mut response = agent.get(self.url(path)).header("Authorization", self.token()).call()?;
        Ok(response.body_mut().read_to_string()?)
    }

    pub fn is_ready(&self) -> bool {
        self.get("/version", REQUEST_TIMEOUT).is_ok()
    }

    pub fn groups(&self) -> Result<Vec<Group>> {
        let groups: RawGroups = serde_json::from_str(&self.get_often("/group")?)?;
        let group = |g: RawProxy| Group { name: g.name, selectable: g.kind == "Selector", now: g.now, members: g.all };
        Ok(groups.proxies.into_iter().map(group).collect())
    }

    pub fn select(&self, group: &str, member: &str) -> Result<()> {
        let path = format!("/proxies/{}", encode(group));
        let body = json!({ "name": member }).to_string();
        Self::agent(REQUEST_TIMEOUT)
            .put(self.url(&path))
            .header("Authorization", self.token())
            .send(body)
            .context(tr!("切换失败", "Could not switch"))?;
        Ok(())
    }

    /// Makes the kernel test the nodes of an automatic group and choose again.
    pub fn retest(&self, group: &str) -> Result<()> {
        let url = encode(crate::delay::URL);
        self.get(&format!("/group/{}/delay?url={url}&timeout={NODE_TIMEOUT_MS}", encode(group)), LONG_TIMEOUT)?;
        Ok(())
    }

    /// The log from now on with every detail, for a few seconds.
    pub fn log(&self) -> Result<impl Iterator<Item = String> + use<>> {
        self.read_log(Self::agent(LONG_TIMEOUT))
    }

    /// The same until the kernel ends or reloads.
    pub fn follow_log(&self) -> Result<impl Iterator<Item = String> + use<>> {
        self.read_log(ureq::Agent::config_builder().proxy(None).build().into())
    }

    fn read_log(&self, agent: ureq::Agent) -> Result<impl Iterator<Item = String> + use<>> {
        #[derive(Deserialize)]
        struct Entry {
            payload: String,
        }
        let request = agent.get(self.url("/logs?level=debug")).header("Authorization", self.token());
        let reader = BufReader::new(
            request.call().context(tr!("无法读取内核日志", "Could not read the kernel log"))?.into_body().into_reader(),
        );
        let payload = |line: String| serde_json::from_str::<Entry>(&line).ok().map(|e| e.payload);
        Ok(reader.lines().map_while(std::result::Result::ok).filter_map(payload))
    }

    /// `rule`, `global` or `direct`.
    pub fn mode(&self) -> Result<String> {
        let config: RawConfig = serde_json::from_str(&self.get_often("/configs")?)?;
        Ok(config.mode.to_lowercase())
    }

    /// The kernel remembers the mode over restarts.
    pub fn set_mode(&self, mode: &str) -> Result<()> {
        let body = json!({ "mode": mode }).to_string();
        let request = Self::agent(REQUEST_TIMEOUT).patch(self.url("/configs")).header("Authorization", self.token());
        request.send(body).context(tr!("切换模式失败", "Could not switch the mode"))?;
        Ok(())
    }

    /// Makes the kernel forget the addresses it was told of names.
    pub fn forget_names(&self) -> Result<()> {
        let request = Self::agent(REQUEST_TIMEOUT).post(self.url("/cache/dns/flush"));
        request.header("Authorization", self.token()).send_empty()?;
        Ok(())
    }

    /// Closes one connection, or all.
    pub fn close(&self, id: Option<&str>) -> Result<()> {
        let path = id.map_or("/connections".into(), |id| format!("/connections/{}", encode(id)));
        let request = Self::agent(REQUEST_TIMEOUT).delete(self.url(&path)).header("Authorization", self.token());
        request.call().context(tr!("断开失败", "Could not close the connection"))?;
        Ok(())
    }
}

fn encode(text: &str) -> String {
    // The kernel looks for the id of a connection as it stands in the path.
    const KEPT: AsciiSet = NON_ALPHANUMERIC.remove(b'-');
    utf8_percent_encode(text, &KEPT).to_string()
}

/// Reads snapshots and works out the rates between them.
pub struct Monitor {
    api: Api,
    previous: Vec<Connection>,
    previous_total: Option<(u64, u64)>,
    at: Instant,
}

impl Monitor {
    pub fn new(api: Api) -> Self {
        Self { api, previous: vec![], previous_total: None, at: Instant::now() }
    }

    /// Those of the last snapshot.
    pub fn connections(&self) -> &[Connection] {
        &self.previous
    }

    pub fn poll(&mut self) -> Result<Snapshot> {
        let raw = serde_json::from_str(&self.api.get_often("/connections")?)?;
        let elapsed = self.at.elapsed();
        self.at = Instant::now();
        Ok(self.advance(raw, elapsed))
    }

    fn advance(&mut self, raw: RawSnapshot, elapsed: Duration) -> Snapshot {
        let mut raw_connections = raw.connections.unwrap_or_default();
        // Our own tests are not the user's traffic.
        let test_rule = format!("inbound={TEST_INBOUND} ");
        raw_connections.retain(|c| !c.rule.starts_with(&test_rule));
        raw_connections.sort_by(|a, b| (&a.start, &a.id).cmp(&(&b.start, &b.id)));
        let rate =
            |now: u64, before: u64| (now.saturating_sub(before) as f64 / elapsed.as_secs_f64().max(0.001)) as u64;
        let mut before: HashMap<String, Connection> = self.previous.drain(..).map(|c| (c.id.clone(), c)).collect();
        let (mut moved_by, mut moved_from, mut moved_to) = (vec![], vec![], vec![]);
        let connections: Vec<Connection> = raw_connections
            .into_iter()
            .map(|c| {
                let before = before.remove(&c.id).map(|b| (b.upload, b.download));
                let (up, down) = before.unwrap_or((c.upload, c.download));
                let (old_up, old_down) = before.unwrap_or_default();
                let moved = Moved(c.upload.saturating_sub(old_up), c.download.saturating_sub(old_down));
                if moved != Moved::default() {
                    let node = c.chains.first().cloned().unwrap_or_default();
                    let path = &c.metadata.process_path;
                    moved_to.push((c.metadata.target().to_owned(), node.clone(), moved));
                    moved_by.push((node, app_of(path).unwrap_or(process_name(path)).to_owned(), moved));
                    moved_from.push((c.metadata.source_ip.clone(), moved));
                }
                let m = c.metadata;
                Connection {
                    host: format!("{}:{}", m.target(), m.destination_port),
                    process: process_name(&m.process_path).to_owned(),
                    app: app_of(&m.process_path).unwrap_or_default().to_owned(),
                    process_path: m.process_path,
                    chain: c.chains,
                    rule: c.rule,
                    start: c.start,
                    source: match m.source_ip.contains(':') {
                        // As the kernel's log has it, and as it can be read again.
                        true => format!("[{}]:{}", m.source_ip, m.source_port),
                        false => format!("{}:{}", m.source_ip, m.source_port),
                    },
                    address: m.destination_ip,
                    network: m.network,
                    upload_rate: rate(c.upload, up),
                    download_rate: rate(c.download, down),
                    upload: c.upload,
                    download: c.download,
                    id: c.id,
                }
            })
            .collect();
        self.previous = connections.clone();
        let mut ended: Vec<Connection> = before.into_values().collect();
        ended.sort_by(|a, b| (&a.start, &a.id).cmp(&(&b.start, &b.id)));
        let total = (raw.upload_total, raw.download_total);
        let previous = self.previous_total.replace(total);
        let (upload, download) = previous.unwrap_or(total);
        // The kernel counts from its start, which is that of the monitor.
        let (old_up, old_down) = previous.unwrap_or_default();
        Snapshot {
            upload_total: total.0,
            download_total: total.1,
            upload_rate: rate(total.0, upload),
            download_rate: rate(total.1, download),
            connections,
            ended,
            moved: Moved(total.0.saturating_sub(old_up), total.1.saturating_sub(old_down)),
            moved_by,
            moved_from,
            moved_to,
        }
    }
}

/// The kernel writes `/path/to/name (user)`.
pub fn process_name(path: &str) -> &str {
    let path = path.rsplit_once(" (").map_or(path, |(path, _)| path);
    path.rsplit('/').next().unwrap_or_default()
}

/// Whether a line of the live log tells of a new connection that is not one of our own tests.
pub fn is_new_connection(line: &str) -> bool {
    let test = format!("[{TEST_INBOUND}]");
    (line.contains("inbound connection to ") || line.contains("inbound packet connection to ")) && !line.contains(&test)
}

/// The outermost app that a program is in: its helpers are often apps themselves.
pub fn app_of(path: &str) -> Option<&str> {
    path.split('/').find(|part| part.ends_with(".app"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_groups_to_the_node() {
        let group =
            |name: &str, now: &str| Group { name: name.into(), selectable: true, now: now.into(), members: vec![] };
        let groups = [group("A", "B"), group("B", "node"), group("L", "L")];
        assert_eq!(node_behind(&groups, "A"), "node");
        assert_eq!(node_behind(&groups, "node"), "node");
        assert_eq!(node_behind(&groups, "L"), "L");
        assert_eq!(path(&groups, "A"), ["A", "B", "node"]);
    }

    #[test]
    fn names_the_app_a_helper_is_in() {
        let helper = "/Applications/A B.app/Contents/Frameworks/B Helper.app/Contents/MacOS/B Helper (me)";
        assert_eq!((app_of(helper), process_name(helper)), (Some("A B.app"), "B Helper"));
        assert_eq!(app_of("/usr/bin/curl (me)"), None);
    }

    #[test]
    fn tells_connections_from_our_own_tests() {
        assert!(is_new_connection("[7 0ms] inbound/tun[tun]: inbound connection to 198.19.0.9:443"));
        assert!(is_new_connection("[7 0ms] inbound/tun[tun]: inbound packet connection to 198.19.0.9:443"));
        assert!(!is_new_connection("[7 0ms] inbound/http[delay-test]: inbound connection to a.example:443"));
        assert!(!is_new_connection("[7 1ms] outbound/direct[DIRECT]: outbound connection to a.example:443"));
    }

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
        assert_eq!((first.moved, &first.moved_by[0].2), (Moved(0, 0), &Moved(0, 1000)));
        assert_eq!((first.moved_to[0].0.as_str(), first.moved_to[0].2), ("1.2.3.4", Moved(0, 1000)));
        let both = format!("[{},{}]", connection("b", "2", 5000), connection("a", "1", 9));
        let next = monitor.advance(raw(&both), second);
        assert_eq!(next.connections.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!(next.connections[1].download_rate, 2000);
        let moved: Vec<u64> = next.moved_by.iter().map(|(_, _, m)| m.1).collect();
        assert_eq!(moved, [9, 4000]);
        assert_eq!((next.download_total, next.download_rate), (2, 0));
        assert!(next.ended.is_empty());
        let test = connection("t", "3", 1).replace(r#""r""#, r#""inbound=delay-test auth_user=node-1 => route(n)""#);
        let with_test = format!("[{},{},{test}]", connection("b", "2", 5000), connection("a", "1", 9));
        assert_eq!(monitor.advance(raw(&with_test), second).connections.len(), 2);
        let mut later = raw("[]");
        later.download_total = 4002;
        let last = monitor.advance(later, second);
        assert_eq!((last.download_rate, last.moved), (2000, Moved(0, 4000)));
        assert_eq!(last.ended.iter().map(|c| (c.id.as_str(), c.download)).collect::<Vec<_>>(), [("a", 9), ("b", 5000)]);
        assert!(monitor.advance(raw("[]"), second).ended.is_empty());
    }
}
