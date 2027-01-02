//! Copies of what the user cannot download again: the rules with their groups, the subscriptions,
//! and the settings.

use crate::chain;
use crate::parse;
use crate::rules;
use crate::subscription::{Subscription, write_private};
use crate::tr;
use crate::vault;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const FOLDER: &str = "backups";
/// The latest backups that are kept.
const KEPT: usize = 10;
/// The days that keep one more each, so a busy hour does not push out last week.
const KEPT_DAYS: usize = 7;
const DAY_MS: u64 = 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Backup {
    pub template: Value,
    pub subscriptions: Vec<Subscription>,
    /// The app's settings as it stores them. Older backups have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings: Option<Value>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// Unix milliseconds, which also name it.
    pub time: u64,
    pub rules: usize,
    pub subscriptions: usize,
}

impl Backup {
    /// Whether the user would call them the same: nodes and times change with every download.
    fn is_same(&self, other: &Backup) -> bool {
        self.template == other.template && self.settings == other.settings && self.chosen() == other.chosen()
    }

    fn chosen(&self) -> Vec<Value> {
        // Nodes put in by hand are the user's too.
        let own = |s: &Subscription| s.is_manual().then(|| json!(s.nodes));
        let chosen = |s: &Subscription| json!([s.name, s.url, s.enabled, s.interval, s.hidden, own(s)]);
        self.subscriptions.iter().map(chosen).collect()
    }

    /// A text that is another one when the user would call them different. It tells nothing of what is in there.
    pub fn mark(&self) -> String {
        let all = json!([self.template, self.settings, self.chosen()]).to_string();
        Sha256::digest(all).iter().map(|b| format!("{b:02x}")).collect()
    }

    /// Readable by the user only: the subscriptions' addresses are secrets.
    pub fn write(&self, path: &Path) -> Result<()> {
        write_private(path, &serde_json::to_vec_pretty(self)?)
    }

    /// The same for a file to keep elsewhere, which nobody can read without the password. An empty one leaves
    /// it open.
    pub fn export(&self, path: &Path, password: &str) -> Result<()> {
        if password.is_empty() {
            return self.write(path);
        }
        write_private(path, &self.seal(password)?)
    }

    pub(crate) fn seal(&self, password: &str) -> Result<Vec<u8>> {
        vault::lock(&serde_json::to_vec(self)?, password)
    }

    pub fn read(path: &Path) -> Result<Self> {
        Self::import(path, "")
    }

    /// Reads a file that may have a password.
    pub fn import(path: &Path, password: &str) -> Result<Self> {
        Self::open(&read_bytes(path)?, password)
    }

    pub(crate) fn open(bytes: &[u8], password: &str) -> Result<Self> {
        let plain = vault::is_locked(bytes).then(|| vault::unlock(bytes, password)).transpose()?;
        let backup: Self = serde_json::from_slice(plain.as_deref().unwrap_or(bytes))
            .ok()
            .context(tr!("这不是云帆的备份文件", "This is not a Yunfan backup"))?;
        if !backup.template["outbounds"].is_array() {
            bail!(tr!("备份中没有策略组", "The backup has no policy groups"));
        }
        Ok(backup)
    }
}

fn read_bytes(path: &Path) -> Result<Vec<u8>> {
    fs::read(path).context(tr!("无法读取备份", "Could not read the backup"))
}

/// Whether the backup in a file needs a password.
pub fn is_locked(path: &Path) -> Result<bool> {
    Ok(vault::is_locked(&read_bytes(path)?))
}

impl Backup {
    /// What in it Yunfan never writes, and could have the kernel run a program or read a file of this Mac. For a
    /// file, which somebody else may have made.
    pub fn stranger(&self) -> Option<String> {
        const KEYS: [&str; 13] = [
            "log",
            "dns",
            "inbounds",
            "outbounds",
            "route",
            "ports",
            "devices",
            "networks",
            "tailscale_relay",
            "names",
            "rule_groups",
            "paused_groups",
            "experimental",
        ];
        const OWN: [&str; 6] = ["direct", "selector", "urltest", "block", "mixed", "tun"];
        let fields = self.template.as_object().into_iter().flatten();
        let mut keys = fields.map(|(key, _)| key.as_str()).filter(|key| !KEYS.contains(key));
        if let Some(key) = keys.next() {
            return Some(key.to_owned());
        }
        // What is no object would make the app panic as it puts something in.
        if let Some(key) = ["dns", "route"].iter().find(|key| self.template.get(**key).is_some_and(|v| !v.is_object()))
        {
            return Some((*key).to_owned());
        }
        let all = ["outbounds", "inbounds"].iter().filter_map(|key| self.template[*key].as_array()).flatten();
        let mut kinds = all.map(|o| o["type"].as_str().unwrap_or_default()).filter(|kind| !OWN.contains(kind));
        if let Some(kind) = kinds.next() {
            return Some(tr!("类型 {kind}", "type {kind}"));
        }
        let mut proxies = self.template["inbounds"].as_array().into_iter().flatten().filter(|i| i["type"] == "mixed");
        // The settings would still say that no other device may use it.
        if let Some(open) = proxies.find(|i| !["127.0.0.1", "::1"].iter().any(|own| i["listen"] == *own)) {
            return Some(tr!("监听地址 {}", "listens at {}", open["listen"]));
        }
        if self.template["inbounds"].as_array().into_iter().flatten().any(|i| i["set_system_proxy"] == true) {
            return Some("set_system_proxy".into());
        }
        if let Some(key) = file_key(&self.template) {
            return Some(key.to_owned());
        }
        let nodes = self.subscriptions.iter().flat_map(|s| &s.nodes).filter_map(|n| n.outbound.as_ref().ok());
        nodes.filter(|n| chain::ends(n).is_none()).find_map(parse::refusal)
    }
}

/// A key that names a file of this Mac.
fn file_key(value: &Value) -> Option<&str> {
    match value {
        Value::Object(all) => {
            // A DNS server has one that is a part of its address, and rules have those of programs.
            let is_address = ["https", "h3"].iter().any(|kind| value["type"] == *kind);
            let is_file =
                |key: &str| (key == "path" && !is_address) || (key.ends_with("_path") && key != "process_path");
            all.keys().find(|key| is_file(key)).map(String::as_str).or_else(|| all.values().find_map(file_key))
        }
        Value::Array(all) => all.iter().find_map(file_key),
        _ => None,
    }
}

/// Keeps `backup`, unless the latest one is the same.
pub fn save(dir: &Path, backup: &Backup) -> Result<()> {
    let folder = dir.join(FOLDER);
    fs::create_dir_all(&folder)?;
    let latest = times(dir).first().and_then(|t| load(dir, *t).ok());
    if latest.is_some_and(|l| l.is_same(backup)) {
        return Ok(());
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
    backup.write(&path(dir, now))?;
    for old in outdated(&times(dir)) {
        fs::remove_file(path(dir, old))?;
    }
    Ok(())
}

/// Newest first. A file that cannot be read is left out.
pub fn list(dir: &Path) -> Vec<Entry> {
    let entry = |time| {
        let backup = load(dir, time).ok()?;
        Some(Entry { time, rules: rules::list(&backup.template).len(), subscriptions: backup.subscriptions.len() })
    };
    times(dir).into_iter().filter_map(entry).collect()
}

pub fn load(dir: &Path, time: u64) -> Result<Backup> {
    Backup::read(&path(dir, time))
}

fn path(dir: &Path, time: u64) -> PathBuf {
    dir.join(FOLDER).join(format!("{time}.json"))
}

/// Newest first.
fn times(dir: &Path) -> Vec<u64> {
    let files = fs::read_dir(dir.join(FOLDER)).into_iter().flatten().flatten();
    let mut times: Vec<u64> =
        files.filter_map(|f| f.file_name().to_str()?.strip_suffix(".json")?.parse().ok()).collect();
    times.sort_by(|a, b| b.cmp(a));
    times
}

fn outdated(times: &[u64]) -> Vec<u64> {
    let mut days = HashSet::new();
    let mut old = vec![];
    for (i, time) in times.iter().enumerate() {
        let is_first_of_day = days.insert(time / DAY_MS);
        if i >= KEPT && !(is_first_of_day && days.len() <= KEPT_DAYS) {
            old.push(*time);
        }
    }
    old
}

#[cfg(test)]
mod tests {
    use super::*;

    fn backup(target: &str) -> Backup {
        Backup {
            template: json!({ "outbounds": [], "route": { "final": target } }),
            subscriptions: vec![],
            settings: None,
        }
    }

    #[test]
    fn keeps_each_change_once() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(list(dir.path()), []);
        save(dir.path(), &backup("A")).unwrap();
        save(dir.path(), &backup("A")).unwrap();
        let entries = list(dir.path());
        assert_eq!((entries.len(), entries[0].rules), (1, 1));
        std::thread::sleep(std::time::Duration::from_millis(2));
        save(dir.path(), &backup("B")).unwrap();
        let entries = list(dir.path());
        assert_eq!(entries.len(), 2);
        assert_eq!(load(dir.path(), entries[0].time).unwrap().template["route"]["final"], "B");
    }

    #[test]
    fn keeps_what_the_user_hid() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = crate::subscription::Store::default();
        store.add("A", "https://a.example").unwrap();
        let mut one = Backup { subscriptions: store.subscriptions, ..backup("A") };
        save(dir.path(), &one).unwrap();
        one.subscriptions[0].hidden.push("n".into());
        save(dir.path(), &one).unwrap();
        assert_eq!(load(dir.path(), list(dir.path())[0].time).unwrap().subscriptions[0].hidden, ["n"]);
    }

    #[test]
    fn finds_what_yunfan_never_writes() {
        let shipped: Value = serde_json::from_str(include_str!("../../app/ext/app-native/src/template.json")).unwrap();
        let with = |change: &dyn Fn(&mut Value)| {
            let mut template = shipped.clone();
            change(&mut template);
            Backup { template, ..backup("A") }.stranger()
        };
        assert_eq!(with(&|_| {}), None);
        // A DNS server has a path that is no file, and a rule that of a program.
        let fine = json!({ "type": "https", "tag": "x", "server": "192.0.2.1", "path": "/dns-query" });
        assert_eq!(with(&|t| t["dns"]["servers"].as_array_mut().unwrap().push(fine.clone())), None);
        let rule = json!({ "process_path": ["/usr/bin/curl"], "action": "reject" });
        assert_eq!(with(&|t| t["route"]["rules"].as_array_mut().unwrap().push(rule.clone())), None);
        let push = |key: &'static str, value: Value| with(&move |t| t[key].as_array_mut().unwrap().push(value.clone()));
        assert!(push("outbounds", json!({ "type": "tor", "tag": "x", "executable_path": "/bin/x" })).is_some());
        assert!(push("inbounds", json!({ "type": "http", "tls": { "key_path": "/x" } })).is_some());
        assert!(with(&|t| t["services"] = json!([])).is_some());
        assert!(with(&|t| t["dns"] = json!("x")).is_some() && with(&|t| t["route"] = json!([])).is_some());
        assert!(with(&|t| t["inbounds"][0]["listen"] = json!("0.0.0.0")).is_some());
        assert!(with(&|t| t["inbounds"][0]["set_system_proxy"] = json!(true)).is_some());
        let hosts = json!({ "type": "hosts", "tag": "x", "path": ["/etc/hosts"] });
        assert!(with(&|t| t["dns"]["servers"].as_array_mut().unwrap().push(hosts.clone())).is_some());
        // Nor do nodes get by that a subscription could not bring, and chains and plain ones do.
        let node = |outbound: Value| {
            let mut store = crate::subscription::Store::default();
            store.add_manual("A", "trojan://p@a.example:443#n").unwrap();
            store.subscriptions[0].nodes[0].outbound = Ok(outbound);
            Backup { subscriptions: store.subscriptions, template: shipped.clone(), settings: None }.stranger()
        };
        assert_eq!(node(json!({ "type": "chain", "entry": "a", "landing": "b" })), None);
        assert_eq!(node(json!({ "type": "trojan", "server": "a.example" })), None);
        assert!(node(json!({ "type": "tor" })).is_some());
    }

    #[test]
    fn keeps_an_exported_one_behind_a_password() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.json");
        backup("secret.example").export(&file, "").unwrap();
        assert!(!is_locked(&file).unwrap());
        assert!(Backup::import(&file, "not needed").is_ok());
        backup("secret.example").export(&file, "口令 1").unwrap();
        assert!(is_locked(&file).unwrap());
        assert!(!fs::read_to_string(&file).unwrap().contains("secret"));
        assert_eq!(Backup::import(&file, "口令 1").unwrap().template["route"]["final"], "secret.example");
        assert!(Backup::import(&file, "口令 2").is_err() && Backup::read(&file).is_err());
    }

    #[test]
    fn refuses_other_files() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.json");
        for text in ["", "{}", r#"{"template":{},"subscriptions":[]}"#] {
            fs::write(&file, text).unwrap();
            assert!(Backup::read(&file).is_err(), "{text}");
        }
    }

    #[test]
    fn keeps_the_latest_and_one_a_day() {
        // Twelve today, then two on each of the nine days before.
        let today = (0..12).map(|i| 100 * DAY_MS + 50 - i);
        let before = (1..10).flat_map(|d| [(100 - d) * DAY_MS + 9, (100 - d) * DAY_MS + 3]);
        let times: Vec<u64> = today.chain(before).collect();
        let old = outdated(&times);
        let kept: Vec<u64> = times.iter().copied().filter(|t| !old.contains(t)).collect();
        assert_eq!(kept.len(), 10 + 6);
        assert_eq!(kept[10], 99 * DAY_MS + 9);
        assert_eq!(kept[15], 94 * DAY_MS + 9);
    }
}
