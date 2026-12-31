//! The user's subscriptions: every one stays visible with its nodes, any number can be enabled.

use crate::import::is_surge;
use crate::parse::{self, Node, notice};
use crate::tr;
use crate::update::Ways;
use crate::{chain, config};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Providers pick the format by client name. Clash YAML is the one nearly all of them serve, and it
/// keeps nodes sing-box cannot use, so the UI can show them with a reason.
const USER_AGENT: &str = "clash.meta";
const TIMEOUT: Duration = Duration::from_secs(30);
/// A blocked address often gives no answer at all.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// How soon a failed download is tried again.
pub(crate) const RETRY_SECONDS: u64 = 30 * 60;
const DAY: u64 = 24 * 60 * 60;
/// How far back the pace of the traffic is taken from, how far apart it is noted, and how long it has to be known.
const PACE_SECONDS: u64 = 7 * DAY;
const PACE_STEP: u64 = DAY / 4;
const PACE_LEAST: u64 = 2 * DAY;
/// Most plans start anew each month, so nothing is said of later.
const LOOK_AHEAD: u64 = 30 * DAY;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Subscription {
    pub id: String,
    pub name: String,
    /// Empty for nodes the user put in by hand.
    pub url: String,
    pub enabled: bool,
    /// Minutes between updates; `None` updates by hand only.
    pub interval: Option<u64>,
    #[serde(default)]
    pub nodes: Vec<Node>,
    /// What the provider wrote in the place of nodes.
    #[serde(default)]
    pub notices: Vec<String>,
    #[serde(default)]
    pub usage: Option<Usage>,
    /// What was used at some of the downloads of the last days, with when, oldest first.
    #[serde(default)]
    pub used_before: Vec<(u64, u64)>,
    /// Unix seconds of the last success.
    #[serde(default)]
    pub updated: Option<u64>,
    /// Unix seconds of the last try.
    #[serde(default)]
    pub tried: Option<u64>,
    /// Why the last update failed. The nodes are then those of the last success.
    #[serde(default)]
    pub error: Option<String>,
    /// Failures since the last success.
    #[serde(default)]
    pub failures: u32,
    /// What the last download that changed anything changed.
    #[serde(default)]
    pub news: Option<News>,
    /// What came along with the nodes at the last success and is not used.
    #[serde(default)]
    pub extras: Extras,
    /// Whether the user brought that in, so there is nothing to tell of it any more.
    #[serde(default)]
    pub has_extras_in: bool,
    /// The nodes the user does not want, by their tags without the name of the subscription.
    #[serde(default)]
    pub hidden: Vec<String>,
    /// What tells the file that nodes without an address came from.
    #[serde(default)]
    pub from: Option<String>,
    /// The names of the nodes the user added to those since, which stay when the file comes in again.
    #[serde(default)]
    pub added: Vec<String>,
}

/// Which nodes a download brought and took away.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct News {
    /// Unix seconds.
    pub at: u64,
    pub added: Vec<String>,
    pub removed: Vec<String>,
    /// The same nodes under other names: the old one, and the new one.
    pub renamed: Vec<(String, String)>,
}

impl News {
    /// `None` when there is nothing to tell, as for the first nodes of all.
    pub fn of(old: &[Node], new: &[Node]) -> Option<Self> {
        let only = |here: &[Node], there: &[Node]| -> Vec<Node> {
            here.iter().filter(|n| !there.iter().any(|o| o.name == n.name)).cloned().collect()
        };
        let (mut removed, mut added, mut renamed) = (only(old, new), only(new, old), vec![]);
        removed.retain(|old| {
            // The server is what makes the node; those that cannot be used have none.
            let same = added.iter().position(|new| old.outbound.is_ok() && new.outbound == old.outbound);
            same.map(|at| renamed.push((old.name.clone(), added.remove(at).name))).is_none()
        });
        let names = |nodes: Vec<Node>| nodes.into_iter().map(|n| n.name).collect::<Vec<_>>();
        let news = Self { at: now(), added: names(added), removed: names(removed), renamed };
        let is_empty = news.added.is_empty() && news.removed.is_empty() && news.renamed.is_empty();
        (!is_empty && !old.is_empty()).then_some(news)
    }
}

/// What a config has besides its nodes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Extras {
    pub rules: usize,
    pub groups: usize,
}

/// Bytes, and unix seconds for `expire`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Usage {
    pub upload: u64,
    pub download: u64,
    pub total: Option<u64>,
    pub expire: Option<u64>,
}

impl Usage {
    fn used(&self) -> u64 {
        self.upload + self.download
    }
}

pub struct Fetched {
    pub nodes: Vec<Node>,
    pub notices: Vec<String>,
    pub usage: Option<Usage>,
    pub extras: Extras,
}

/// Blocks; call it off the UI thread.
pub fn fetch(url: &str, ways: &Ways) -> Result<Fetched> {
    let mut response = ask(url, ways)?;
    let usage = response.headers().get("subscription-userinfo").and_then(|h| h.to_str().ok()).map(parse_usage);
    let body = response.body_mut().read_to_string().context(tr!("读取失败", "Could not read it"))?;
    let (nodes, notices) = notice::split(parse::parse(&body)?);
    Ok(Fetched { nodes, notices, usage, extras: parse::extras(&body) })
}

/// Whether a subscription can hold this, so its address can be asked again. Any line with an address
/// reads as a link, so one of the nodes has to be of use, and a config of Surge is none.
pub fn can_follow(body: &str) -> bool {
    !is_surge(body) && parse::parse(body).is_ok_and(|nodes| has_usable(&nodes))
}

fn has_usable(nodes: &[Node]) -> bool {
    nodes.iter().any(|n| n.outbound.is_ok())
}

/// The text behind an address, asked for as a subscription is.
pub fn download(url: &str, ways: &Ways) -> Result<String> {
    ask(url, ways)?.body_mut().read_to_string().context(tr!("读取失败", "Could not read it"))
}

/// Asks directly first: some providers turn away addresses from abroad. Many of their own addresses are
/// blocked, though, and those answer by another way.
fn ask(url: &str, ways: &Ways) -> Result<ureq::http::Response<ureq::Body>> {
    let config = ureq::Agent::config_builder().timeout_connect(Some(CONNECT_TIMEOUT));
    let direct: ureq::Agent = config.timeout_global(Some(TIMEOUT)).build().into();
    let get = |agent: &ureq::Agent| agent.get(url).header("User-Agent", USER_AGENT).call();
    let error = match get(&direct) {
        Ok(response) => return Ok(response),
        Err(error) => error,
    };
    // Without encryption the node could read the address, which is as good as a password. And what is
    // not there is not there by another way either.
    let may_differ = url.starts_with("https://") && !matches!(error, ureq::Error::StatusCode(401 | 404));
    let ways = if may_differ { ways.around(TIMEOUT) } else { vec![] };
    if let Some(response) = ways.iter().find_map(|agent| get(agent).ok()) {
        return Ok(response);
    }
    Err(error).context(tr!("下载失败", "Download failed"))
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
    /// Whether the user does not want the node with this tag.
    pub fn hides(&self, tag: &str) -> bool {
        tag.strip_prefix(&config::tag_prefix(&self.name)).is_some_and(|node| self.hidden.iter().any(|h| h == node))
    }

    /// Where the nodes stand that the user added: behind those of the file, which may have the same names.
    fn places_of_added(&self) -> Vec<usize> {
        let mut names = self.added.clone();
        let mut is_added = |at: &usize| {
            let found = names.iter().position(|name| *name == self.nodes[*at].name);
            found.map(|found| names.swap_remove(found)).is_some()
        };
        let mut places: Vec<usize> = (0..self.nodes.len()).rev().filter(|at| is_added(at)).collect();
        places.reverse();
        places
    }

    /// Records an update. A failure keeps the nodes in use.
    pub fn apply(&mut self, result: Result<Fetched>) {
        self.tried = Some(now());
        // A notice of the provider, that it has ended, reads as a node when there is an address in it.
        let is_worse = |f: &Fetched| !has_usable(&f.nodes) && has_usable(&self.nodes);
        let result = result.and_then(|f| {
            if is_worse(&f) {
                bail!(tr!("内容中没有可以使用的节点", "It has no usable nodes"))
            } else {
                Ok(f)
            }
        });
        match result {
            Ok(fetched) => {
                // Those kept by an earlier version of the app are no nodes that went away.
                let (before, _) = notice::split(std::mem::take(&mut self.nodes));
                self.news = News::of(&before, &fetched.nodes).or(self.news.take());
                (self.nodes, self.notices) = (fetched.nodes, fetched.notices);
                self.note_usage(fetched.usage, now());
                self.extras = fetched.extras;
                self.updated = Some(now());
                self.error = None;
                self.failures = 0;
            }
            Err(e) => {
                self.error = Some(format!("{e:#}"));
                self.failures += 1;
            }
        }
    }

    fn note_usage(&mut self, usage: Option<Usage>, now: u64) {
        let used = usage.as_ref().map(Usage::used);
        self.used_before.retain(|(at, before)| at + PACE_SECONDS >= now && used.is_some_and(|used| used >= *before));
        // A few a day are enough, however often it is downloaded.
        if let Some(used) = used.filter(|_| self.used_before.last().is_none_or(|(at, _)| at + PACE_STEP <= now)) {
            self.used_before.push((now, used));
        }
        self.usage = usage;
    }

    /// Unix seconds when the traffic is used up at the pace of the last days. `None` when it lasts for a
    /// month or until the end, or when too few days are known. Providers do not tell when they start anew.
    pub fn runs_out(&self) -> Option<u64> {
        let (usage, at) = (self.usage.as_ref()?, self.updated?);
        let (since, before) = *self.used_before.first()?;
        let (days, used) = (at.checked_sub(since)?, usage.used().checked_sub(before)?);
        let left = usage.total?.checked_sub(usage.used()).filter(|left| *left > 0)?;
        if days < PACE_LEAST || used == 0 {
            return None;
        }
        let end = at + (left as f64 / used as f64 * days as f64) as u64;
        (end <= at + LOOK_AHEAD && usage.expire.is_none_or(|expire| end < expire)).then_some(end)
    }

    /// Whether its nodes were put in by hand, so there is nothing to download.
    pub fn is_manual(&self) -> bool {
        self.url.is_empty()
    }

    /// Whether the groups get any node from it.
    pub fn gives_nodes(&self) -> bool {
        self.enabled && has_usable(&self.nodes)
    }

    pub fn is_due(&self) -> bool {
        let Some(interval) = self.interval.filter(|_| !self.is_manual()) else { return false };
        let wait = if self.failures > 0 { RETRY_SECONDS.min(interval * 60) } else { interval * 60 };
        self.tried.is_none_or(|t| now() >= t + wait)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Store {
    pub subscriptions: Vec<Subscription>,
}

impl Store {
    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        serde_json::from_slice(&fs::read(path)?).context(tr!("订阅文件损坏", "The subscriptions file is damaged"))
    }

    /// Replaces the file in one step, readable by the user only: it holds credentials.
    pub fn save(&self, path: &Path) -> Result<()> {
        write_private(path, &serde_json::to_vec_pretty(self)?)
    }

    /// Names are unique because they tell the nodes of different subscriptions apart.
    /// One without a name is called after its host.
    pub fn add(&mut self, name: &str, url: &str) -> Result<&mut Subscription> {
        check_url(url)?;
        self.push(&self.named(name, host_of(url)), url)
    }

    /// Adds nodes from share links, or a config's text, that no address gives.
    pub fn add_manual(&mut self, name: &str, text: &str) -> Result<()> {
        let nodes = parse_manual(text)?;
        let subscription = self.push(&self.named(name, &tr!("手动", "Manual")), "")?;
        subscription.interval = None;
        subscription.nodes = nodes;
        Ok(())
    }

    /// Puts these nodes in the place of those that came from there before, or adds them. Gives the name
    /// they have, another one when that is taken.
    pub(crate) fn put_manual(&mut self, name: &str, from: &str, nodes: Vec<Node>) -> Result<String> {
        if let Some(same) = self.subscriptions.iter_mut().find(|s| s.is_manual() && s.from.as_deref() == Some(from)) {
            let added: Vec<Node> = same.places_of_added().into_iter().map(|at| same.nodes[at].clone()).collect();
            same.added = added.iter().map(|n| n.name.clone()).collect();
            same.nodes = nodes.into_iter().chain(added).collect();
            same.enabled = true;
            return Ok(same.name.clone());
        }
        let name = self.unused_name(name);
        let subscription = self.push(&name, "")?;
        subscription.interval = None;
        (subscription.nodes, subscription.from) = (nodes, Some(from.into()));
        Ok(name)
    }

    pub(crate) fn at(&mut self, url: &str) -> Option<&mut Subscription> {
        self.subscriptions.iter_mut().find(|s| s.url == url)
    }

    /// Gives the subscription with this address these nodes, which were just downloaded, and turns it on:
    /// what is brought in with them goes through them. Adds one when there is none.
    pub(crate) fn follow(&mut self, name: &str, url: &str, nodes: Vec<Node>) -> Result<&mut Subscription> {
        if self.at(url).is_none() {
            self.add(&self.unused_name(name), url)?;
        }
        let subscription = self.at(url).context(tr!("没有这个订阅", "No such subscription"))?;
        (subscription.nodes, subscription.notices) = notice::split(nodes);
        (subscription.enabled, subscription.has_extras_in) = (true, true);
        (subscription.updated, subscription.tried) = (Some(now()), Some(now()));
        (subscription.error, subscription.failures) = (None, 0);
        Ok(subscription)
    }

    fn named(&self, name: &str, other: &str) -> String {
        if name.trim().is_empty() { self.unused_name(other) } else { name.into() }
    }

    pub(crate) fn unused_name(&self, name: &str) -> String {
        unused(&plain(name), |name| self.subscriptions.iter().all(|s| s.name != name))
    }

    /// Adds more nodes to those put in by hand.
    pub fn add_nodes(&mut self, id: &str, text: &str) -> Result<()> {
        let subscription = self.manual(id)?;
        let nodes = parse_manual(text)?;
        if subscription.from.is_some() {
            subscription.added.extend(nodes.iter().map(|n| n.name.clone()));
        }
        subscription.nodes.extend(nodes);
        Ok(())
    }

    /// Removes one node put in by hand. `name` is what stood there, so a list that changed
    /// meanwhile loses no other.
    pub fn remove_node(&mut self, id: &str, index: usize, name: &str) -> Result<()> {
        let subscription = self.manual(id)?;
        let is_added = subscription.places_of_added().contains(&index);
        let nodes = &mut subscription.nodes;
        if nodes.get(index).is_none_or(|n| n.name != name) {
            bail!(tr!("节点已变化，请重试", "The nodes have changed. Try again"));
        }
        nodes.remove(index);
        if let Some(at) = subscription.added.iter().position(|added| is_added && added == name) {
            subscription.added.remove(at);
        }
        Ok(())
    }

    /// Adds a node that goes in by one node and comes out of another, given by their tags.
    pub fn add_chain(&mut self, name: &str, entry: &str, landing: &str) -> Result<()> {
        chain::link(&config::nodes(&self.subscriptions), entry, landing).map_err(anyhow::Error::msg)?;
        let short = |tag: &str| tag.split_once(" / ").map_or(tag, |(_, name)| name).to_owned();
        let own = || format!("{} → {}", short(entry), short(landing));
        let name = Some(name.trim()).filter(|n| !n.is_empty()).map_or_else(own, str::to_owned);
        let node = chain::node(&name, entry, landing);
        let is_chains = |s: &&mut Subscription| s.is_manual() && s.nodes.iter().any(|n| n.protocol == chain::PROTOCOL);
        if let Some(chains) = self.subscriptions.iter_mut().find(is_chains) {
            if chains.from.is_some() {
                chains.added.push(name);
            }
            chains.nodes.push(node);
            return Ok(());
        }
        let source = self.push(&self.unused_name(&tr!("链式", "Chain")), "")?;
        (source.interval, source.nodes) = (None, vec![node]);
        Ok(())
    }

    /// Takes a node out of use, or brings it back. `node` is its tag without the name of the subscription.
    pub fn hide(&mut self, id: &str, node: &str, is_hidden: bool) -> Result<()> {
        let subscription =
            self.subscriptions.iter_mut().find(|s| s.id == id).context(tr!("没有这个订阅", "No such subscription"))?;
        subscription.hidden.retain(|h| h != node);
        if is_hidden {
            subscription.hidden.push(node.into());
        }
        Ok(())
    }

    fn manual(&mut self, id: &str) -> Result<&mut Subscription> {
        self.subscriptions
            .iter_mut()
            .find(|s| s.id == id && s.is_manual())
            .context(tr!("没有这组节点", "No such nodes"))
    }

    fn push(&mut self, name: &str, url: &str) -> Result<&mut Subscription> {
        let name = self.free_name(name, None)?;
        let millis = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
        self.subscriptions.push(Subscription {
            id: format!("{millis:x}-{}", self.subscriptions.len()),
            name,
            url: url.into(),
            enabled: true,
            interval: Some(24 * 60),
            nodes: vec![],
            notices: vec![],
            usage: None,
            used_before: vec![],
            updated: None,
            tried: None,
            error: None,
            failures: 0,
            extras: Extras::default(),
            has_extras_in: false,
            news: None,
            hidden: vec![],
            from: None,
            added: vec![],
        });
        Ok(self.subscriptions.last_mut().expect("just pushed"))
    }

    /// Changes the name, and the address when one is given. The nodes stay until the next update.
    pub fn edit(&mut self, id: &str, name: &str, url: Option<&str>) -> Result<()> {
        let name = self.free_name(name, Some(id))?;
        if let Some(url) = url {
            check_url(url)?;
        }
        let subscription =
            self.subscriptions.iter_mut().find(|s| s.id == id).context(tr!("没有这个订阅", "No such subscription"))?;
        let old = std::mem::replace(&mut subscription.name, name.clone());
        if let Some(url) = url.filter(|url| *url != subscription.url) {
            subscription.url = url.into();
            subscription.used_before.clear();
            // What another address has was not looked at yet.
            (subscription.extras, subscription.has_extras_in) = (Extras::default(), false);
        }
        self.follow_name(&old, &name);
        Ok(())
    }

    /// Lets chains go on with the nodes of a subscription that has a new name.
    pub fn follow_name(&mut self, old: &str, new: &str) {
        let (old, new) = (config::tag_prefix(old), config::tag_prefix(new));
        for node in self.subscriptions.iter_mut().flat_map(|s| &mut s.nodes) {
            if let Ok(outbound) = &mut node.outbound {
                chain::rename(outbound, &old, &new);
            }
        }
    }

    fn free_name(&self, name: &str, own_id: Option<&str>) -> Result<String> {
        let name = plain(name);
        if name.is_empty() {
            bail!(tr!("请填写名称", "Enter a name"));
        }
        if self.subscriptions.iter().any(|s| s.name == name && Some(s.id.as_str()) != own_id) {
            bail!(tr!("名称已被使用：{name}", "The name is taken: {name}"));
        }
        Ok(name)
    }
}

/// A name without what stands between those of a subscription and its node.
pub(crate) fn plain(name: &str) -> String {
    name.replace(" / ", "/").trim().to_owned()
}

/// The host of an address, without what may be a password.
pub fn host_of(url: &str) -> &str {
    // One without a path may go on with a question right away.
    let host = url.split('/').nth(2).and_then(|rest| rest.split(['?', '#']).next());
    host.unwrap_or_default().rsplit('@').next().unwrap_or_default()
}

/// This name, with a number when it is taken.
pub(crate) fn unused(name: &str, is_free: impl Fn(&str) -> bool) -> String {
    let mut names = std::iter::once(name.to_owned()).chain((2..).map(|n| format!("{name} {n}")));
    names.find(|n| is_free(n)).unwrap_or_default()
}

/// The nodes in what the user pasted, when at least one can be used.
fn parse_manual(text: &str) -> Result<Vec<Node>> {
    let nodes = parse::parse(text).ok().context(tr!(
        "没有识别到节点。每行粘贴一个节点链接，例如 vless://…",
        "No nodes found. Paste one node link per line, such as vless://…"
    ))?;
    if let Some(Err(reason)) = nodes.iter().map(|n| &n.outbound).find(|_| nodes.iter().all(|n| n.outbound.is_err())) {
        bail!(tr!("节点不能使用：{reason}", "The node cannot be used: {reason}"));
    }
    Ok(nodes)
}

fn check_url(url: &str) -> Result<()> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        bail!(tr!(
            "订阅链接应以 http:// 或 https:// 开头",
            "The subscription link must start with http:// or https://"
        ));
    }
    Ok(())
}

pub fn write_private(path: &Path, bytes: &[u8]) -> Result<()> {
    // Beside a file the user chose there may be others of theirs: no name they could have.
    let mut temp = path.as_os_str().to_owned();
    temp.push(".yunfan-tmp");
    let temp = PathBuf::from(temp);
    let _ = fs::remove_file(&temp);
    let mut file = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&temp)?;
    file.write_all(bytes)?;
    // Without it a Mac that loses its power can have the new name on an empty file.
    // SAFETY: the file is open, and nothing of ours is touched.
    unsafe { libc::fcntl(file.as_raw_fd(), libc::F_BARRIERFSYNC) };
    fs::rename(&temp, path)?;
    Ok(())
}

/// The unix second it is.
pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::delay::TestEntry;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;

    /// What a download asks the kernel for when `url` gives no answer directly.
    fn asked_of_kernel(scheme: &str) -> Option<String> {
        let closed = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let kernel = TcpListener::bind("127.0.0.1:0").unwrap();
        kernel.set_nonblocking(true).unwrap();
        let entry = TestEntry { port: kernel.local_addr().unwrap().port(), password: "p".into() };
        let url = format!("{scheme}://127.0.0.1:{closed}/list");
        let asked = std::thread::spawn(move || {
            for _ in 0..200 {
                if let Ok((stream, _)) = kernel.accept() {
                    stream.set_nonblocking(false).unwrap();
                    let mut line = String::new();
                    BufReader::new(stream).read_line(&mut line).unwrap();
                    return Some(line);
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            None
        });
        let error = download(&url, &Ways { kernel: Some(entry) }).unwrap_err();
        assert_eq!(error.to_string(), "下载失败");
        asked.join().unwrap()
    }

    #[test]
    fn goes_through_the_kernel_only_when_nothing_can_read_the_address() {
        assert!(asked_of_kernel("https").unwrap().starts_with("CONNECT 127.0.0.1:"));
        assert_eq!(asked_of_kernel("http"), None);
    }

    #[test]
    fn failed_update_keeps_nodes() {
        let mut store = Store::default();
        let sub = store.add("A", "https://example.com").unwrap();
        let nodes = parse::parse("trojan://p@h.example:443#n").unwrap();
        sub.apply(Ok(Fetched { nodes, notices: vec![], usage: None, extras: Extras::default() }));
        sub.apply(Err(anyhow::anyhow!("下载失败")));
        assert_eq!(sub.nodes.len(), 1);
        assert_eq!(sub.error.as_deref(), Some("下载失败"));
        assert!(store.add("A", "https://other.example").is_err());
    }

    #[test]
    fn tells_what_an_update_changed() {
        let mut store = Store::default();
        let sub = store.add("A", "https://a.example").unwrap();
        let mut update = |links: &str| {
            let nodes = parse::parse(links).unwrap();
            sub.apply(Ok(Fetched { nodes, notices: vec![], usage: None, extras: Extras::default() }));
            sub.news.clone()
        };
        assert_eq!(update("trojan://p@a.example:443#a\ntrojan://p@b.example:443#b\ntrojan://p@c.example:443#c"), None);
        let next = "trojan://p@a.example:443#a\ntrojan://p@b.example:443#new\ntrojan://p@d.example:443#d";
        let news = update(next).unwrap();
        assert_eq!((news.added.as_slice(), news.removed.as_slice()), (&["d".to_owned()][..], &["c".to_owned()][..]));
        assert_eq!(news.renamed, [("b".to_owned(), "new".to_owned())]);
        // What did not change anything has no news of its own.
        assert_eq!(update(next), Some(news));
    }

    #[test]
    fn keeps_notices_apart_from_the_nodes() {
        let node = |name: &str| format!("trojan://p@h.example:443#{name}");
        let links =
            |names: &[&str]| parse::parse(&names.iter().map(|n| node(n)).collect::<Vec<_>>().join("\n")).unwrap();
        let notices = [
            "剩余流量：60 GB",
            "套餐到期：2027-01-26",
            "距离下次重置剩余：9 天",
            "建议：感到卡顿请切换到专线节点",
            "找不到官网:https://a.example",
            "Expire: 2027-01-26",
            "Traffic: 1 GB / 60 GB",
        ];
        let real = ["香港01丨直连", "日本 建议看视频", "US Traffic Optimized", "三网优化 2x", "Telegram 专用"];
        let mut store = Store::default();
        let sub = store.add("A", "https://a.example").unwrap();
        // As an earlier version kept them.
        sub.nodes = links(&[&notices[..], &real[..]].concat());
        let mut update = |names: &[&str]| {
            let (nodes, notices) = notice::split(links(names));
            sub.apply(Ok(Fetched { nodes, notices, usage: None, extras: Extras::default() }));
            (sub.nodes.iter().map(|n| n.name.clone()).collect::<Vec<_>>(), sub.notices.clone(), sub.news.clone())
        };
        assert_eq!(
            update(&[&notices[..], &real[..]].concat()),
            (real.map(str::to_owned).to_vec(), notices.map(str::to_owned).to_vec(), None)
        );
        // Their words change each time, which is no news.
        assert_eq!(update(&[&["剩余流量：59 GB"], &real[..]].concat()).2, None);
        // With the address of the provider in each name, they are the nodes.
        assert_eq!(update(&["HK https://a.example", "JP https://a.example"]).0.len(), 2);
    }

    #[test]
    fn a_notice_with_an_address_is_no_update() {
        let notice = "Your plan has ended, see https://shop.example";
        assert!(!can_follow(notice) && !can_follow("[Proxy]\nHK = ss, a.example, 1\ntrojan://p@h.example:443#n"));
        assert!(can_follow("trojan://p@h.example:443#n"));
        let mut store = Store::default();
        let sub = store.follow("A", "https://a.example", parse::parse("trojan://p@h.example:443#n").unwrap()).unwrap();
        let fetched =
            Fetched { nodes: parse::parse(notice).unwrap(), notices: vec![], usage: None, extras: Extras::default() };
        sub.apply(Ok(fetched));
        assert_eq!((sub.nodes[0].name.as_str(), sub.failures), ("n", 1));
        // What came along from one address says nothing of the next.
        let id = sub.id.clone();
        store.edit(&id, "B", Some("https://a.example")).unwrap();
        assert!(store.subscriptions[0].has_extras_in);
        store.edit(&id, "B", Some("https://b.example")).unwrap();
        assert!(!store.subscriptions[0].has_extras_in);
    }

    #[test]
    fn a_failed_download_is_tried_again_sooner() {
        let mut store = Store::default();
        let sub = store.add("A", "https://a.example").unwrap();
        assert!(sub.is_due());
        sub.apply(Err(anyhow::anyhow!("下载失败")));
        assert_eq!((sub.failures, sub.is_due()), (1, false));
        sub.tried = Some(now() - RETRY_SECONDS);
        assert!(sub.is_due());
        sub.failures = 0;
        assert!(!sub.is_due());
    }

    #[test]
    fn keeps_nodes_put_in_by_hand() {
        let mut store = Store::default();
        for text in ["", "a.example", "ssr://x"] {
            assert!(store.add_manual("Own", text).is_err(), "{text}");
        }
        assert!(store.subscriptions.is_empty());
        store.add_manual("Own", "trojan://p@h.example:443#n").unwrap();
        let id = store.subscriptions[0].id.clone();
        store.add_nodes(&id, "trojan://p@h.example:443#m\nssr://x").unwrap();
        assert!(!store.subscriptions[0].is_due());
        assert!(store.remove_node(&id, 0, "m").is_err());
        store.remove_node(&id, 0, "n").unwrap();
        let names: Vec<_> = store.subscriptions[0].nodes.iter().map(|n| n.name.as_str()).collect();
        assert_eq!(names, ["m", "ssr"]);
        let other = store.add("B", "https://b.example").unwrap().id.clone();
        assert!(store.add_nodes(&other, "trojan://p@h.example:443#n").is_err());
    }

    #[test]
    fn a_host_has_nothing_of_the_password() {
        let urls =
            ["https://a.example/s/x", "https://a.example?token=x", "https://u:p@a.example#x", "https://a.example"];
        assert_eq!(urls.map(host_of), ["a.example"; 4]);
    }

    #[test]
    fn names_what_has_no_name() {
        let mut store = Store::default();
        for name in ["", " "] {
            store.add(name, "https://user:secret@a.example/token").unwrap();
            store.add_manual(name, "trojan://p@h.example:443#n").unwrap();
        }
        let names: Vec<_> = store.subscriptions.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["a.example", "手动", "a.example 2", "手动 2"]);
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
    fn tells_when_the_traffic_runs_out() {
        let mut store = Store::default();
        let sub = store.add("A", "https://a.example").unwrap();
        let mut after = |days: u64, used: u64, expire: Option<u64>| {
            let at = 1_000 * DAY + days * DAY;
            sub.note_usage(Some(Usage { upload: 0, download: used, total: Some(100), expire }), at);
            sub.updated = Some(at);
            sub.runs_out().map(|end| (end - 1_000 * DAY) / DAY)
        };
        // One day says little.
        assert_eq!((after(0, 10, None), after(1, 20, None)), (None, None));
        assert_eq!(after(2, 30, None), Some(9));
        // The end comes first, or it lasts for long.
        assert_eq!(after(2, 30, Some(1_005 * DAY)), None);
        assert_eq!(after(4, 31, None), Some(17));
        // Only the last days count.
        assert_eq!(after(10, 32, None), None);
        // A new month starts anew, and so does what is used up.
        assert_eq!((after(11, 5, None), after(13, 25, None)), (None, Some(20)));
        assert_eq!(after(14, 100, None), None);
    }

    #[test]
    fn writes_over_no_other_file() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("work.tmp"), "theirs").unwrap();
        write_private(&dir.path().join("work.json"), b"ours").unwrap();
        assert_eq!(fs::read_to_string(dir.path().join("work.tmp")).unwrap(), "theirs");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
    }

    #[test]
    fn keeps_what_parts_a_node_from_its_subscription_out_of_names() {
        let mut store = Store::default();
        assert_eq!(store.add("Work / Backup", "https://a.example").unwrap().name, "Work/Backup");
        let id = store.subscriptions[0].id.clone();
        store.edit(&id, "A / B", None).unwrap();
        assert_eq!(store.subscriptions[0].name, "A/B");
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
