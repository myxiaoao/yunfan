//! Backups on a server of the user's, over WebDAV. They have the user's subscriptions in them, so they leave this
//! Mac only behind a password of their own.

use crate::backup::Backup;
use crate::subscription::{now, write_private};
use crate::tr;
use crate::update::Ways;
use crate::vault;
use anyhow::{Context, Result, bail};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use fancy_regex::Regex;
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::io::ErrorKind;
use std::net::Ipv4Addr;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use ureq::http::{Request, Response, StatusCode};
use ureq::{Agent, Body};

/// Not among the settings, as those go into each backup.
const FILE: &str = "webdav.json";
/// How many each Mac keeps there.
const KEPT: usize = 10;
const TIMEOUT: Duration = Duration::from_secs(60);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// How long after a failure the next try is due.
const RETRY: u64 = 60 * 60;
const MOST_LISTED: u64 = 8 << 20;
const MOST_READ: u64 = 128 << 20;
const PLAIN: &str = "<?xml version=\"1.0\"?><propfind xmlns=\"DAV:\"><prop><resourcetype/></prop></propfind>";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Place {
    /// The address of a folder, or empty without any.
    pub url: String,
    pub user: String,
    pub password: String,
    /// What opens the backups.
    pub lock: String,
    /// Hours between them; `None` for those by hand only.
    pub hours: Option<u64>,
    /// Tells the backups of this Mac from those of others in the same folder.
    id: String,
    /// Unix seconds of the last one, and of the last try.
    pub done: Option<u64>,
    tried: Option<u64>,
    /// What the last one had in it, to leave out one that is the same.
    sent: String,
    /// The name of that one.
    last: String,
    /// Why the last try failed.
    pub error: Option<String>,
    /// Failures since the last one.
    pub failures: u32,
}

/// A backup on the server.
#[derive(Debug, Clone, PartialEq)]
pub struct Copy {
    pub name: String,
    /// Unix milliseconds.
    pub time: u64,
    /// Whether it is of this Mac.
    pub own: bool,
}

impl Place {
    pub fn load(dir: &Path) -> Result<Self> {
        match std::fs::read(dir.join(FILE)) {
            Ok(bytes) => serde_json::from_slice(&bytes).context(tr!("{FILE} 格式错误", "{FILE} is damaged")),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }

    pub fn save(&self, dir: &Path) -> Result<()> {
        write_private(&dir.join(FILE), &serde_json::to_vec_pretty(self)?)
    }

    pub fn is_set(&self) -> bool {
        !self.url.is_empty()
    }

    /// The same for another place, or with other words. An empty password is the one before, as long as nobody else
    /// would get it.
    pub fn changed(&self, url: &str, user: &str, password: &str, lock: &str, hours: Option<u64>) -> Result<Self> {
        let (url, user) = (folder(url)?, user.trim().to_owned());
        let is_same = url == self.url && user == self.user;
        let password = match password {
            "" if is_same || user.is_empty() => self.password.clone(),
            "" => bail!(tr!("请填写密码", "Enter the password")),
            new => new.to_owned(),
        };
        let lock = if lock.is_empty() { self.lock.clone() } else { lock.to_owned() };
        if lock.is_empty() {
            bail!(tr!("请设置备份密码", "Choose a password for the backups"));
        }
        let mut id = self.id.clone();
        if id.is_empty() {
            let mut bytes = [0; 4];
            getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("{e}"))?;
            id = bytes.iter().map(|b| format!("{b:02x}")).collect();
        }
        // Another place has none of them yet, and those with another password are of no use with this one.
        let keeps = is_same && lock == self.lock;
        let kept = if keeps { self.clone() } else { Self::default() };
        Ok(Self { url, user, password, lock, hours, id, tried: None, error: None, failures: 0, ..kept })
    }

    /// The same without a server. This Mac still knows its backups when the user chooses one again.
    pub fn forgotten(self) -> Self {
        Self { id: self.id, ..Self::default() }
    }

    /// Whether the time for the next one has come.
    pub fn is_due(&self, now: u64) -> bool {
        let Some(hours) = self.hours.filter(|_| self.is_set()) else { return false };
        let waits = self.failures > 0 && self.tried.is_some_and(|tried| tried <= now && now < tried + RETRY);
        // A clock that was put back must not hold them up.
        !waits && self.done.is_none_or(|done| done > now || done + hours * 60 * 60 <= now)
    }

    /// Notes what came of a try.
    pub fn note(&mut self, result: &Result<()>) {
        let now = now();
        self.tried = Some(now);
        match result {
            Ok(()) => (self.done, self.error, self.failures) = (Some(now), None, 0),
            Err(e) => (self.error, self.failures) = (Some(format!("{e:#}")), self.failures + 1),
        }
    }

    /// Takes over what came of a try with `other`, unless the user chose another place or other words meanwhile.
    pub fn learn(&mut self, other: Self) {
        let way = |p: &Self| [&p.url, &p.user, &p.password, &p.lock].map(String::clone);
        if way(self) == way(&other) {
            *self = Self { hours: self.hours, ..other };
        }
    }

    /// Puts a backup there, and takes out the oldest of this Mac. With `only_new` one that is the same as the last
    /// is left out, as long as that is still there.
    pub fn put(&mut self, backup: &Backup, ways: &Ways, only_new: bool) -> Result<()> {
        let mark = backup.mark();
        let agent = self.reach(ways)?;
        if only_new && mark == self.sent && self.list(&agent)?.iter().any(|copy| copy.name == self.last) {
            return Ok(());
        }
        let time = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
        let name = format!("yunfan-{}-{time}.json", self.id);
        self.ask(&agent, "PUT", &name, &backup.seal(&self.lock)?, &[("Content-Type", "application/json")])?;
        (self.sent, self.last) = (mark, name);
        // It is safe there by now. What cannot be cleared away is tried again with the next.
        let all = self.list(&agent).unwrap_or_default();
        // By a clock that was put back the new one can seem to be the oldest.
        for old in all.iter().filter(|copy| copy.own && copy.name != self.last).skip(KEPT - 1) {
            let _ = self.ask(&agent, "DELETE", &old.name, &[], &[]);
        }
        Ok(())
    }

    /// Those there, the newest first.
    pub fn copies(&self, ways: &Ways) -> Result<Vec<Copy>> {
        self.list(&self.reach(ways)?)
    }

    pub fn get(&self, name: &str, ways: &Ways) -> Result<Backup> {
        if self.copy(name).is_none() {
            bail!(tr!("没有这个备份", "There is no such backup"));
        }
        let mut answer = self.ask(&self.reach(ways)?, "GET", name, &[], &[])?;
        let read = answer.body_mut().with_config().limit(MOST_READ).read_to_vec();
        let read = read.context(could_not_read())?;
        // One that anybody can write would put its own rules and nodes in the place of the user's.
        if !vault::is_locked(&read) {
            bail!(tr!(
                "这个文件没有加密，不是云帆上传的备份",
                "This file is not encrypted, so it is no backup that Yunfan put there"
            ));
        }
        Backup::open(&read, &self.lock).context(tr!(
            "打不开这个备份。改过备份密码的话，先换回备份时用的密码",
            "Could not open this backup. If you have changed the password for backups since, go back to the earlier one first"
        ))
    }

    /// The way to the server, with the folder made when it is not there yet. Directly at first; what is blocked can
    /// answer by another way.
    fn reach(&self, ways: &Ways) -> Result<Agent> {
        let direct = Agent::config_builder().timeout_connect(Some(CONNECT_TIMEOUT)).timeout_global(Some(TIMEOUT));
        let direct: Agent = direct.build().into();
        // Without encryption a node could read the password.
        let others = || if self.url.starts_with("https://") { ways.around(TIMEOUT) } else { vec![] };
        let look = |agent: &Agent| self.send(agent, "PROPFIND", "", PLAIN.as_bytes(), &[("Depth", "0")]);
        let (agent, answer) = match look(&direct) {
            Ok(answer) => (direct, answer),
            Err(error) => others()
                .into_iter()
                .find_map(|agent| look(&agent).ok().map(|answer| (agent, answer)))
                .ok_or(error)
                .with_context(|| tr!("连接不上 WebDAV 服务器", "Could not reach the WebDAV server"))?,
        };
        if matches!(answer.status(), StatusCode::NOT_FOUND | StatusCode::CONFLICT) {
            self.ask(&agent, "MKCOL", "", &[], &[])?;
        } else {
            accepted(&answer)?;
            if answer.status() != StatusCode::MULTI_STATUS {
                bail!(tr!("这个网址不是 WebDAV 文件夹", "There is no WebDAV folder at this address"));
            }
        }
        Ok(agent)
    }

    fn list(&self, agent: &Agent) -> Result<Vec<Copy>> {
        let mut answer = self.ask(agent, "PROPFIND", "", PLAIN.as_bytes(), &[("Depth", "1")])?;
        let text = answer.body_mut().with_config().limit(MOST_LISTED).read_to_string().context(could_not_read())?;
        // Servers name the namespace as they like. The names of backups have nothing in them to decode.
        let href = Regex::new(r"<(?:[\w-]+:)?href[^>]*>\s*([^<]*?)\s*</")?;
        let names = href.captures_iter(&text).flatten().filter_map(|found| Some(found.get(1)?.as_str().to_owned()));
        let mut copies: Vec<Copy> = names.filter_map(|path| self.copy(path.rsplit('/').next()?)).collect();
        copies.sort_by_key(|copy| Reverse(copy.time));
        Ok(copies)
    }

    /// What a name tells, when it is that of a backup.
    fn copy(&self, name: &str) -> Option<Copy> {
        let (id, time) = name.strip_prefix("yunfan-")?.strip_suffix(".json")?.split_once('-')?;
        let is_id = id.len() == 8 && id.bytes().all(|b| b.is_ascii_hexdigit());
        let time = time.bytes().all(|b| b.is_ascii_digit()).then(|| time.parse().ok())??;
        is_id.then(|| Copy { name: name.to_owned(), time, own: id == self.id })
    }

    fn ask(&self, agent: &Agent, way: &str, name: &str, body: &[u8], more: &[(&str, &str)]) -> Result<Response<Body>> {
        let answer = self.send(agent, way, name, body, more)?;
        accepted(&answer)?;
        Ok(answer)
    }

    fn send(
        &self,
        agent: &Agent,
        way: &str,
        name: &str,
        body: &[u8],
        more: &[(&str, &str)],
    ) -> Result<Response<Body>, ureq::Error> {
        let mut request = Request::builder().method(way).uri(format!("{}{name}", self.url));
        if !self.user.is_empty() {
            let who = STANDARD.encode(format!("{}:{}", self.user, self.password));
            request = request.header("Authorization", format!("Basic {who}"));
        }
        for (key, value) in more {
            request = request.header(*key, *value);
        }
        // To another place the backup and the password would go without the user knowing.
        let config = agent.configure_request(request.body(body)?).max_redirects(0).max_redirects_will_error(false);
        agent.run(config.allow_non_standard_methods(true).http_status_as_error(false).build())
    }
}

fn could_not_read() -> String {
    tr!("读取失败", "Could not read it")
}

/// The address of a folder as the requests need it.
fn folder(url: &str) -> Result<String> {
    let wrong = || tr!("请填写 https:// 开头的网址", "Enter an address that begins with https://");
    let mut url = url::Url::parse(url.trim()).ok().with_context(wrong)?;
    if !url.username().is_empty() || url.password().is_some() {
        bail!(tr!("用户名和密码不要写在网址里", "Do not put the user name and the password into the address"));
    }
    let is_near = match url.host() {
        Some(url::Host::Ipv4(ip)) => ip.is_private() || ip == Ipv4Addr::LOCALHOST,
        Some(url::Host::Domain(name)) => name == "localhost" || name.ends_with(".local") || name.ends_with(".lan"),
        _ => false,
    };
    // Anybody on the way could read the password.
    if url.scheme() != "https" && !(url.scheme() == "http" && is_near) {
        bail!(tr!(
            "请填写 https:// 开头的网址；只有局域网里的服务器可以用 http://",
            "Enter an address that begins with https://. Only a server in the local network can do with http://"
        ));
    }
    url.set_query(None);
    url.set_fragment(None);
    Ok(format!("{}/", url.as_str().trim_end_matches('/')))
}

/// Why the server did not do it.
fn accepted(answer: &Response<Body>) -> Result<()> {
    let status = answer.status();
    if status.is_success() {
        return Ok(());
    }
    bail!(match status.as_u16() {
        401 => tr!("用户名或密码不对", "The user name or the password is wrong"),
        403 => tr!("服务器不允许写入这个文件夹", "The server does not let you use this folder"),
        404 => tr!("服务器上没有这个备份", "The server does not have this backup"),
        405 => tr!("这个网址不是 WebDAV 文件夹", "There is no WebDAV folder at this address"),
        409 => tr!("上一级文件夹不存在，请先建好", "The folder above does not exist. Create it first"),
        507 => tr!("服务器的空间不够", "The server is full"),
        300..=399 =>
            tr!("服务器转到了别的网址，请直接填写那个网址", "The server sends on to another address. Enter that one"),
        code => tr!("服务器返回 {code}", "The server answered {code}"),
    });
}
