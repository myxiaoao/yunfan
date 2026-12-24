//! The user's subscriptions: every one stays visible with its nodes, any number can be enabled.

use crate::parse::{self, Node};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Providers pick the format by client name. Clash YAML is the one nearly all of them serve, and it
/// keeps nodes sing-box cannot use, so the UI can show them with a reason.
const USER_AGENT: &str = "clash.meta";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Subscription {
    pub id: String,
    pub name: String,
    pub url: String,
    pub enabled: bool,
    /// Minutes between updates; `None` updates by hand only.
    pub interval: Option<u64>,
    #[serde(default)]
    pub nodes: Vec<Node>,
    #[serde(default)]
    pub usage: Option<Usage>,
    /// Unix seconds of the last success.
    #[serde(default)]
    pub updated: Option<u64>,
    /// Unix seconds of the last try.
    #[serde(default)]
    pub tried: Option<u64>,
    /// Why the last update failed. The nodes are then those of the last success.
    #[serde(default)]
    pub error: Option<String>,
}

/// Bytes, and unix seconds for `expire`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Usage {
    pub upload: u64,
    pub download: u64,
    pub total: Option<u64>,
    pub expire: Option<u64>,
}

pub struct Fetched {
    pub nodes: Vec<Node>,
    pub usage: Option<Usage>,
}

/// Blocks; call it off the UI thread.
pub fn fetch(url: &str) -> Result<Fetched> {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(30))).build().into();
    let mut response = agent.get(url).header("User-Agent", USER_AGENT).call().context("下载失败")?;
    let usage = response.headers().get("subscription-userinfo").and_then(|h| h.to_str().ok()).map(parse_usage);
    let body = response.body_mut().read_to_string().context("读取失败")?;
    Ok(Fetched { nodes: parse::parse(&body)?, usage })
}

fn parse_usage(header: &str) -> Usage {
    let field = |name: &str| {
        let (_, value) = header.split(';').filter_map(|f| f.trim().split_once('=')).find(|(k, _)| *k == name)?;
        value.parse::<f64>().ok().map(|n| n as u64).filter(|n| *n > 0)
    };
    Usage {
        upload: field("upload").unwrap_or(0),
        download: field("download").unwrap_or(0),
        total: field("total"),
        expire: field("expire"),
    }
}

impl Subscription {
    /// Records an update. A failure keeps the nodes in use.
    pub fn apply(&mut self, result: Result<Fetched>) {
        self.tried = Some(now());
        match result {
            Ok(fetched) => {
                self.nodes = fetched.nodes;
                self.usage = fetched.usage;
                self.updated = Some(now());
                self.error = None;
            }
            Err(e) => self.error = Some(format!("{e:#}")),
        }
    }

    pub fn is_due(&self) -> bool {
        let Some(interval) = self.interval else { return false };
        self.tried.is_none_or(|t| now() >= t + interval * 60)
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Store {
    pub subscriptions: Vec<Subscription>,
}

impl Store {
    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        serde_json::from_slice(&fs::read(path)?).context("订阅文件损坏")
    }

    /// Replaces the file in one step, readable by the user only: it holds credentials.
    pub fn save(&self, path: &Path) -> Result<()> {
        write_private(path, &serde_json::to_vec_pretty(self)?)
    }

    /// Names are unique because they tell the nodes of different subscriptions apart.
    pub fn add(&mut self, name: &str, url: &str) -> Result<&mut Subscription> {
        let name = self.free_name(name, None)?;
        check_url(url)?;
        let millis = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
        self.subscriptions.push(Subscription {
            id: format!("{millis:x}-{}", self.subscriptions.len()),
            name,
            url: url.into(),
            enabled: true,
            interval: Some(24 * 60),
            nodes: vec![],
            usage: None,
            updated: None,
            tried: None,
            error: None,
        });
        Ok(self.subscriptions.last_mut().expect("just pushed"))
    }

    /// Changes the name, and the address when one is given. The nodes stay until the next update.
    pub fn edit(&mut self, id: &str, name: &str, url: Option<&str>) -> Result<()> {
        let name = self.free_name(name, Some(id))?;
        if let Some(url) = url {
            check_url(url)?;
        }
        let subscription = self.subscriptions.iter_mut().find(|s| s.id == id).context("没有这个订阅")?;
        subscription.name = name;
        if let Some(url) = url {
            subscription.url = url.into();
        }
        Ok(())
    }

    fn free_name(&self, name: &str, own_id: Option<&str>) -> Result<String> {
        let name = name.trim();
        if name.is_empty() {
            bail!("请填写订阅名称");
        }
        if self.subscriptions.iter().any(|s| s.name == name && Some(s.id.as_str()) != own_id) {
            bail!("已有同名订阅：{name}");
        }
        Ok(name.into())
    }
}

fn check_url(url: &str) -> Result<()> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        bail!("订阅链接应以 http:// 或 https:// 开头");
    }
    Ok(())
}

pub fn write_private(path: &Path, bytes: &[u8]) -> Result<()> {
    let temp = path.with_extension("tmp");
    let _ = fs::remove_file(&temp);
    fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&temp)?.write_all(bytes)?;
    fs::rename(&temp, path)?;
    Ok(())
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_update_keeps_nodes() {
        let mut store = Store::default();
        let sub = store.add("A", "https://example.com").unwrap();
        let nodes = parse::parse("trojan://p@h.example:443#n").unwrap();
        sub.apply(Ok(Fetched { nodes, usage: None }));
        sub.apply(Err(anyhow::anyhow!("下载失败")));
        assert_eq!(sub.nodes.len(), 1);
        assert_eq!(sub.error.as_deref(), Some("下载失败"));
        assert!(store.add("A", "https://other.example").is_err());
    }

    #[test]
    fn edits_name_and_address() {
        let mut store = Store::default();
        let id = store.add("A", "https://a.example").unwrap().id.clone();
        store.add("B", "https://b.example").unwrap();
        assert!(store.edit(&id, "B", None).is_err());
        assert!(store.edit(&id, "C", Some("a.example")).is_err());
        assert_eq!(store.subscriptions[0].name, "A");
        store.edit(&id, "A", Some("https://c.example")).unwrap();
        store.edit(&id, " C ", None).unwrap();
        assert_eq!(
            (store.subscriptions[0].name.as_str(), store.subscriptions[0].url.as_str()),
            ("C", "https://c.example")
        );
    }

    #[test]
    fn reads_usage_header() {
        let usage = parse_usage("upload=1; download=2; total=1.5E3; expire=");
        assert_eq!(usage, Usage { upload: 1, download: 2, total: Some(1500), expire: None });
    }

    #[test]
    fn store_round_trip_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("subscriptions.json");
        let mut store = Store::default();
        store.add("A", "https://example.com").unwrap().nodes =
            parse::parse("ssr://x\ntrojan://p@h.example:443#n").unwrap();
        store.save(&path).unwrap();
        store.save(&path).unwrap();
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        let loaded = Store::load(&path).unwrap();
        assert!(loaded.subscriptions[0].nodes[0].outbound.is_err());
        assert!(loaded.subscriptions[0].nodes[1].outbound.is_ok());
    }
}
