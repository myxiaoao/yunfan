//! The rule sets the rules name. The app downloads them, so they can be updated at any time and
//! tell how old they are; the kernel reads the files, and again when one changes.
//!
//! A set without a file stays as the template has it, and the kernel downloads it by itself.
//!
//! The user's own have no address: the template has what is in them, and [`crate::slots`] gives them files.

use crate::destination::Destination;
use crate::import::{list, readable};
use crate::kernel;
use crate::ports;
use crate::rules;
use crate::subscription::{RETRY_SECONDS, now, write_private};
use crate::tr;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

const FOLDER: &str = "rule-sets";
/// The key of the app's own for a set only the app downloads: one in the words of Clash or Surge, which
/// it puts in the kernel's, or one that was there before the first node. The kernel starts without it.
const FOREIGN: &str = "list";
/// The key of the app's own for one of the user's own as they wrote it, with their order and comments.
const TEXT: &str = "text";
/// Where the common sets are.
const COMMON: &str = "https://raw.githubusercontent.com/MetaCubeX/meta-rules-dat/sing/geo/geosite/{name}.srs";
const STATE_FILE: &str = "state.json";
/// GitHub, where most sets come from, turns away who asks for many at once.
const WORKERS: usize = 3;
/// How long to wait before asking again a server that is busy.
const PATIENCE: [Duration; 2] = [Duration::from_secs(2), Duration::from_secs(6)];
/// What the kernel's binary sets begin with.
const BINARY: &[u8] = b"SRS";
const MAX_SIZE: u64 = 64 << 20;

#[derive(Debug, Clone, PartialEq)]
pub struct RuleSet {
    pub name: String,
    /// Where it comes from; `None` for one that is not downloaded.
    pub url: Option<String>,
    /// What is in it, one condition to a line; for the user's own only.
    pub text: Option<String>,
    pub state: State,
}

/// How the downloads of a set went.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    /// Unix seconds of the last success.
    pub updated: Option<u64>,
    /// Unix seconds of the last try.
    pub tried: Option<u64>,
    /// Failures since the last success.
    pub failures: u32,
    pub error: Option<String>,
    etag: Option<String>,
    /// Unix seconds since when no set has had the file, as [`tidy`] saw it.
    unused: Option<u64>,
}

impl RuleSet {
    /// Whether it is time to download it, which a failure makes sooner. `minutes` is between
    /// updates; `None` updates by hand only.
    pub fn is_due(&self, minutes: Option<u64>) -> bool {
        let (Some(_), Some(minutes)) = (&self.url, minutes) else { return false };
        let is_old = self.state.updated.is_none_or(|t| now() >= t + minutes * 60);
        is_old && (self.state.failures == 0 || self.state.tried.is_none_or(|t| now() >= t + RETRY_SECONDS))
    }
}

/// The names of the sets that have an address or a domain. One that is not downloaded yet has none.
pub fn with_host(template: &Value, dir: &Path, binary: &Path, host: &str) -> Vec<String> {
    let to = Destination::new(host, 0);
    let holds = |set: &Value| match own_rules(set) {
        Some(rules) => rules.iter().any(|rule| to.meets_any(rule)),
        None => remote_url(set).map(|url| file(dir, &url)).filter(|f| f.exists()).is_some_and(|file| {
            let format = if starts_binary(&file) { "binary" } else { "source" };
            let mut command = Command::new(binary);
            let output =
                command.args(["rule-set", "match", "--disable-color", "-f", format]).arg(file).arg(host).output();
            // It tells of a match in its log, and of none with nothing.
            output.is_ok_and(|o| o.status.success() && [o.stdout, o.stderr].concat().windows(5).any(|w| w == b"match"))
        }),
    };
    let sets = template["route"]["rule_set"].as_array().into_iter().flatten();
    sets.filter(|s| holds(s)).filter_map(|s| s["tag"].as_str().map(str::to_owned)).collect()
}

/// The rules in a set; `None` while it is not downloaded.
pub(crate) fn content(set: &Value, dir: &Path, binary: &Path) -> Option<Vec<Value>> {
    if let Some(rules) = own_rules(set) {
        return Some(rules.clone());
    }
    let file = remote_url(set).map(|url| file(dir, &url)).filter(|f| f.exists())?;
    let text = if starts_binary(&file) {
        // The kernel only writes it to a file. Sets of one address share theirs, and may be read at once.
        let opened = file.with_extension(format!("{}.json", id(set["tag"].as_str()?)));
        let output = Command::new(binary).args(["rule-set", "decompile", "-o"]).arg(&opened).arg(&file).output();
        let text = fs::read(&opened);
        let _ = fs::remove_file(&opened);
        output.is_ok_and(|o| o.status.success()).then_some(text.ok()?)?
    } else {
        fs::read(&file).ok()?
    };
    let mut source: Value = serde_json::from_slice(&text).ok()?;
    serde_json::from_value(source["rules"].take()).ok()
}

/// In the order of the template.
pub fn list(template: &Value, dir: &Path) -> Vec<RuleSet> {
    let states = load(dir);
    let sets = template["route"]["rule_set"].as_array().into_iter().flatten();
    sets.filter_map(|set| {
        let url = remote_url(set);
        // The state is that of the address, so another one starts anew.
        let state = url.as_ref().and_then(|u| states.get(&id(u)).cloned()).unwrap_or_default();
        Some(RuleSet { name: set["tag"].as_str()?.to_owned(), url, text: text_of(set), state })
    })
    .collect()
}

/// Adds one to download. Without an address it is one of the common sets, by its name there. One in
/// the words of Clash or Surge is marked, and put in the kernel's as it comes.
pub fn add(template: &mut Value, name: &str, url: &str) -> Result<()> {
    let name = name.trim();
    check_name(template, name)?;
    push(template, remote(name, url)?)
}

/// Has one that is downloaded come from another address. The rules that name it stay as they are.
pub fn set_url(template: &mut Value, name: &str, url: &str) -> Result<()> {
    if url.trim().is_empty() {
        bail!(tr!("请填写网址", "Enter a URL"));
    }
    let new = remote(name, url)?;
    let sets = template.pointer_mut("/route/rule_set").and_then(Value::as_array_mut);
    let mut downloaded = sets.into_iter().flatten().filter(|s| s["type"] == "remote");
    let set = downloaded
        .find(|s| s["tag"] == name)
        .and_then(Value::as_object_mut)
        .context(tr!("没有这个规则集", "No such rule set"))?;
    // What else somebody wrote about it is not about its address.
    for key in ["url", "format", FOREIGN] {
        match new.get(key) {
            Some(value) => drop(set.insert(key.into(), value.clone())),
            None => drop(set.shift_remove(key)),
        }
    }
    Ok(())
}

fn remote(name: &str, url: &str) -> Result<Value> {
    let url = url.trim();
    let url = if url.is_empty() { COMMON.replace("{name}", name) } else { url.to_owned() };
    if !url.starts_with("https://") && !url.starts_with("http://") {
        bail!(tr!("网址应以 http:// 或 https:// 开头", "The URL must start with http:// or https://"));
    }
    let url = readable(&url).map_err(anyhow::Error::msg)?;
    let path = url.split('?').next().unwrap_or(&url);
    let is_own = path.ends_with(".srs") || path.ends_with(".json");
    let format = if path.ends_with(".srs") { "binary" } else { "source" };
    let mut set = json!({ "type": "remote", "tag": name, "url": url, "update_interval": "1d", "format": format });
    if !is_own {
        set[FOREIGN] = json!(true);
    }
    Ok(set)
}

/// These values of one kind of rule as lines of a set.
pub fn lines(kind: &str, values: &[String]) -> Result<String> {
    let line = |value: &String| match kind {
        "domain_suffix" => Ok(format!("+.{}", rules::domain(value))),
        "domain" => Ok(rules::domain(value).to_owned()),
        "domain_keyword" => Ok(format!("DOMAIN-KEYWORD,{value}")),
        "ip_cidr" => Ok(value.clone()),
        "port" => Ok(format!("DST-PORT,{value}")),
        _ => bail!(tr!("这种条件不能做成规则集", "Such a condition cannot be in a rule set")),
    };
    Ok(values.iter().map(line).collect::<Result<Vec<_>>>()?.join("\n"))
}

/// Adds one of the user's own, with a condition to a line.
pub fn add_own(template: &mut Value, name: &str, text: &str) -> Result<()> {
    let name = name.trim();
    check_name(template, name)?;
    let rules = list::to_rules(text)?;
    push(template, json!({ "type": "inline", "tag": name, "rules": rules, TEXT: text }))
}

/// Puts these lines in one of the user's own.
pub fn edit(template: &mut Value, name: &str, text: &str) -> Result<()> {
    let rules = list::to_rules(text)?;
    let sets = template.pointer_mut("/route/rule_set").and_then(Value::as_array_mut);
    let mut own = sets.into_iter().flatten().filter(|s| own_rules(s).is_some());
    let set = own.find(|s| s["tag"] == name).context(tr!("没有这个规则集", "No such rule set"))?;
    set["rules"] = json!(rules);
    set[TEXT] = json!(text);
    Ok(())
}

/// Takes out what the kernel does not know.
pub(crate) fn strip(config: &mut Value) {
    let sets = config.pointer_mut("/route/rule_set").and_then(Value::as_array_mut);
    sets.into_iter().flatten().filter_map(Value::as_object_mut).for_each(|set| drop(set.shift_remove(TEXT)));
}

/// What is in one of the user's own, which has it in the template.
pub(crate) fn own_rules(set: &Value) -> Option<&Vec<Value>> {
    set["rules"].as_array()
}

/// As the user wrote it, unless somebody changed the rules in the template since.
fn text_of(set: &Value) -> Option<String> {
    let rules = own_rules(set)?;
    let written = set[TEXT].as_str().filter(|text| list::to_rules(text).is_ok_and(|r| r == *rules));
    Some(written.map_or_else(|| list::to_text(rules), str::to_owned))
}

fn check_name(template: &Value, name: &str) -> Result<()> {
    if name.is_empty() || name.contains(char::is_whitespace) {
        bail!(tr!("请填写规则集名称，不能有空格", "Enter a name for the rule set, without spaces"));
    }
    if template["route"]["rule_set"].as_array().into_iter().flatten().any(|s| s["tag"] == name) {
        bail!(tr!("已有同名规则集：{name}", "There already is a rule set of this name: {name}"));
    }
    Ok(())
}

fn push(template: &mut Value, set: Value) -> Result<()> {
    let route = template["route"].as_object_mut().context(tr!("模板缺少 route", "The template has no route"))?;
    let sets = route.entry("rule_set").or_insert_with(|| json!([]));
    sets.as_array_mut()
        .context(tr!("模板的 route.rule_set 格式错误", "The route.rule_set of the template is damaged"))?
        .push(set);
    Ok(())
}

/// Lets the kernel start before these are downloaded, which happens once there is a node.
pub fn put_off(template: &mut Value, names: &[String]) {
    let sets = template.pointer_mut("/route/rule_set").and_then(Value::as_array_mut);
    let wanted = sets.into_iter().flatten().filter(|s| names.iter().any(|n| s["tag"] == n.as_str()));
    wanted.for_each(|set| set[FOREIGN] = json!(true));
}

/// The set that comes from this address.
pub(crate) fn name_of(template: &Value, url: &str) -> Option<String> {
    let mut sets = template["route"]["rule_set"].as_array().into_iter().flatten();
    sets.find(|s| remote_url(s).as_deref() == Some(url)).and_then(|s| s["tag"].as_str().map(str::to_owned))
}

/// Adds one under this name or one like it, and gives the name.
pub(crate) fn add_as(template: &mut Value, name: &str, url: &str) -> Result<String> {
    let name = name.trim().replace(char::is_whitespace, "-");
    let is_free =
        |n: &String| template["route"]["rule_set"].as_array().into_iter().flatten().all(|s| s["tag"] != n.as_str());
    let mut names = std::iter::once(name.clone()).chain((2..).map(|n| format!("{name}-{n}")));
    let name = names.find(is_free).unwrap_or_default();
    add(template, &name, url)?;
    Ok(name)
}

/// The name of the set from this address, which is added when there is none.
pub fn ensure(template: &mut Value, name: &str, url: &str) -> Result<String> {
    match name_of(template, url) {
        Some(name) => Ok(name),
        None => add_as(template, name, url),
    }
}

fn count(rules: &Value, name: &str) -> usize {
    rules.as_array().into_iter().flatten().filter(|r| names_set(r, name)).count()
}

/// How many routing rules name it.
pub fn uses(template: &Value, name: &str) -> usize {
    count(&template["route"]["rules"], name)
}

/// Removes one that no rule names.
pub fn remove(template: &mut Value, name: &str) -> Result<()> {
    let count = [&template["route"]["rules"], &template["dns"]["rules"]].map(|rules| count(rules, name));
    if count[0] > 0 {
        bail!(tr!(
            "还有 {} 条规则在使用「{name}」，删除这些规则后才能删除",
            "Rules still use “{name}” ({}). Delete them before you delete it",
            count[0]
        ));
    }
    let mut ports = ports::list(template).into_iter();
    if let Some(port) = ports.find(|p| p.rules.iter().any(|r| names_set(r, name))) {
        bail!(tr!(
            "端口 {} 的规则在使用「{name}」，不能删除",
            "Rules of port {} use “{name}”, so it cannot be deleted",
            port.port
        ));
    }
    if count[1] > 0 {
        bail!(tr!("DNS 分流在使用「{name}」，不能删除", "DNS rules use “{name}”, so it cannot be deleted"));
    }
    let sets = template["route"]["rule_set"].as_array_mut().context(tr!("没有这个规则集", "No such rule set"))?;
    let index = sets.iter().position(|s| s["tag"] == name).context(tr!("没有这个规则集", "No such rule set"))?;
    sets.remove(index);
    Ok(())
}

/// A set that a rule names and that is not there.
pub(crate) fn missing(config: &Value) -> Option<String> {
    let sets = config["route"]["rule_set"].as_array().into_iter().flatten();
    let there: Vec<&str> = sets.filter_map(|s| s["tag"].as_str()).collect();
    let rules = [&config["route"]["rules"], &config["dns"]["rules"]];
    let mut names = rules.into_iter().flat_map(|r| r.as_array().into_iter().flatten()).flat_map(named);
    names.find(|name| !there.contains(name)).map(str::to_owned)
}

/// The sets that a rule names, and those within it.
fn named(rule: &Value) -> Vec<&str> {
    let sets = &rule["rule_set"];
    let own = sets.as_str().into_iter().chain(sets.as_array().into_iter().flatten().filter_map(Value::as_str));
    own.chain(rule["rules"].as_array().into_iter().flatten().flat_map(named)).collect()
}

pub(crate) fn names_set(rule: &Value, name: &str) -> bool {
    named(rule).contains(&name)
}

/// Lets the kernel read the sets that were downloaded from their files.
pub fn use_files(config: &mut Value, dir: &Path) {
    // Asking by index would put a `null` where there are none.
    let sets = config.pointer_mut("/route/rule_set").and_then(Value::as_array_mut);
    for set in sets.into_iter().flatten() {
        let Some(path) = remote_url(set).map(|url| file(dir, &url)).filter(|p| p.exists()) else {
            // The kernel could not read what it would download, or not reach it before there is a node.
            // Until the app has it, nothing is in it.
            if set.get(FOREIGN).is_some() {
                *set = json!({ "type": "inline", "tag": set["tag"], "rules": [{ "domain": ["nothing.invalid"] }] });
            }
            continue;
        };
        let is_binary = set.get(FOREIGN).is_some() && starts_binary(&path);
        let format = if is_binary { "binary" } else { format(set) };
        *set = json!({ "type": "local", "tag": set["tag"], "format": format, "path": path });
    }
}

fn starts_binary(path: &Path) -> bool {
    let mut start = [0; BINARY.len()];
    fs::File::open(path).and_then(|mut f| f.read_exact(&mut start)).is_ok() && start == BINARY
}

/// Downloads the sets of the template with these names, some at a time. Failures are kept in
/// their state; whether any set got its first file.
pub fn update(template: &Value, dir: &Path, names: &[String], agent: &ureq::Agent, binary: &Path) -> Result<bool> {
    let sets = template["route"]["rule_set"].as_array().map(Vec::as_slice).unwrap_or_default();
    let wanted: Vec<(&Value, String)> = sets
        .iter()
        .filter(|s| names.iter().any(|n| s["tag"] == n.as_str()))
        .filter_map(|s| Some((s, remote_url(s)?)))
        .collect();
    fs::create_dir_all(dir.join(FOLDER))?;
    let (states, is_new, next) = (Mutex::new(load(dir)), Mutex::new(false), AtomicUsize::new(0));
    std::thread::scope(|scope| {
        for _ in 0..WORKERS.min(wanted.len()) {
            scope.spawn(|| {
                while let Some((set, url)) = wanted.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let path = file(dir, url);
                    let had_file = path.exists();
                    let etag = states.lock().ok().and_then(|s| s.get(&id(url))?.etag.clone()).filter(|_| had_file);
                    let result = download(agent, url, etag, &path, set, binary);
                    let (Ok(mut states), Ok(mut is_new)) = (states.lock(), is_new.lock()) else { return };
                    *is_new |= result.is_ok() && !had_file;
                    states.entry(id(url)).or_default().apply(result);
                }
            });
        }
    });
    let states = states.into_inner().unwrap_or_default();
    write_private(&dir.join(FOLDER).join(STATE_FILE), &serde_json::to_vec_pretty(&states)?)?;
    Ok(is_new.into_inner().unwrap_or_default())
}

/// Takes out the files that no set of the template has had for a day: a set may come back by an undo or from a backup,
/// one that was just downloaded may be for a set that is about to come, and the kernel still reads that of one that is
/// about to go.
pub fn tidy(template: &Value, dir: &Path) -> Result<()> {
    const KEPT: u64 = 24 * 60 * 60;
    let sets = template["route"]["rule_set"].as_array().into_iter().flatten();
    let used: Vec<String> = sets.filter_map(remote_url).map(|url| id(&url)).collect();
    let folder = dir.join(FOLDER);
    let before = load(dir);
    let mut states = before.clone();
    for entry in fs::read_dir(&folder)?.flatten() {
        let path = entry.path();
        let Some(id) =
            path.file_stem().and_then(|s| s.to_str()).filter(|_| path.extension().is_some_and(|e| e == "srs"))
        else {
            continue;
        };
        let state = states.entry(id.to_owned()).or_default();
        if used.iter().any(|u| u == id) {
            state.unused = None;
        } else if now() >= *state.unused.get_or_insert_with(now) + KEPT {
            fs::remove_file(&path)?;
        }
    }
    states.retain(|id, _| used.contains(id) || folder.join(id).with_extension("srs").exists());
    if states != before {
        write_private(&folder.join(STATE_FILE), &serde_json::to_vec_pretty(&states)?)?;
    }
    Ok(())
}

impl State {
    fn apply(&mut self, result: Result<Option<String>>) {
        self.tried = Some(now());
        match result {
            Ok(etag) => {
                *self = State { updated: self.tried, tried: self.tried, etag, ..State::default() };
            }
            Err(e) => {
                self.failures += 1;
                self.error = Some(format!("{e:#}"));
            }
        }
    }
}

/// Replaces the file at `path` when there is a newer one, and gives what names that version. The
/// kernel would not start with a file it cannot read, so it is asked first.
fn download(
    agent: &ureq::Agent,
    url: &str,
    etag: Option<String>,
    path: &Path,
    set: &Value,
    binary: &Path,
) -> Result<Option<String>> {
    let mut response = ask(agent, url, etag.as_deref())?;
    if response.status() == 304 {
        return Ok(etag);
    }
    let new_etag = response.headers().get("etag").and_then(|h| h.to_str().ok()).map(str::to_owned);
    let mut bytes =
        response.body_mut().with_config().limit(MAX_SIZE).read_to_vec().context(tr!("下载失败", "Download failed"))?;
    // An address without an ending can have a set of the kernel's own behind it.
    let is_foreign = set.get(FOREIGN).is_some();
    let format = if is_foreign && bytes.starts_with(BINARY) { "binary" } else { format(set) };
    // Neither has one the kernel's own words begin like.
    if is_foreign && format != "binary" && !bytes.trim_ascii_start().starts_with(b"{") {
        bytes = serde_json::to_vec(&list::to_source(&String::from_utf8_lossy(&bytes))?)?;
    }
    // Another name than `write_private` uses for its own.
    let new = path.with_extension("new");
    write_private(&new, &bytes)?;
    let result = check(binary, &new, format)
        .context(tr!("下载的不是有效的规则集", "What was downloaded is not a valid rule set"))
        .and_then(|()| Ok(fs::rename(&new, path)?));
    if result.is_err() {
        let _ = fs::remove_file(&new);
    }
    result.map(|()| new_etag)
}

fn ask(agent: &ureq::Agent, url: &str, etag: Option<&str>) -> Result<ureq::http::Response<ureq::Body>> {
    let mut waits = PATIENCE.iter();
    loop {
        let mut request = agent.get(url);
        if let Some(etag) = etag {
            request = request.header("If-None-Match", etag);
        }
        match request.call() {
            Err(ureq::Error::StatusCode(429 | 500..)) if let Some(wait) = waits.next() => std::thread::sleep(*wait),
            Err(ureq::Error::StatusCode(404)) => {
                bail!(tr!("没有找到这个规则集，请检查名称或网址", "This rule set was not found. Check the name or URL"))
            }
            Err(ureq::Error::StatusCode(429)) => bail!(tr!(
                "服务器限制了下载次数，稍后会自动重试",
                "The server limits downloads. It will be tried again later"
            )),
            result => return result.context(tr!("下载失败", "Download failed")),
        }
    }
}

/// Fails with the kernel's words when it cannot read a file of rules.
pub(crate) fn check(binary: &Path, file: &Path, format: &str) -> Result<()> {
    let mut command = Command::new(binary);
    // To look for something in it, the kernel has to understand all of it. Only that finds a wrong pattern.
    match format {
        "source" => command.args(["rule-set", "match", "--disable-color"]).arg(file).arg("a.example"),
        _ => command.args(["rule-set", "decompile", "--disable-color", "-o", "/dev/null"]).arg(file),
    };
    let output = command.output().context(tr!("无法运行 sing-box", "Could not run sing-box"))?;
    if !output.status.success() {
        bail!(kernel::fatal(&output.stderr));
    }
    Ok(())
}

fn remote_url(set: &Value) -> Option<String> {
    let tag = set["tag"].as_str()?;
    (set["type"] == "remote").then(|| Some(set["url"].as_str()?.replace("{tag}", tag)))?
}

/// The kernel's own guess when the template does not say.
fn format(set: &Value) -> &str {
    let is_json = || set["url"].as_str().is_some_and(|u| u.ends_with(".json"));
    set["format"].as_str().unwrap_or(if is_json() { "source" } else { "binary" })
}

fn load(dir: &Path) -> BTreeMap<String, State> {
    let bytes = fs::read(dir.join(FOLDER).join(STATE_FILE)).unwrap_or_default();
    serde_json::from_slice(&bytes).unwrap_or_default()
}

fn file(dir: &Path, url: &str) -> PathBuf {
    dir.join(FOLDER).join(id(url)).with_extension("srs")
}

/// A name for the file of an address: names of sets may hold any character.
pub(crate) fn id(url: &str) -> String {
    Sha256::digest(url).iter().take(8).map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_out_the_files_of_sets_that_are_gone() {
        let dir = tempfile::tempdir().unwrap();
        let mut t = json!({ "outbounds": [], "route": { "rules": [], "rule_set": [] } });
        add(&mut t, "kept", "https://a.example/kept.srs").unwrap();
        let mut with_gone = t.clone();
        add(&mut with_gone, "gone", "https://a.example/gone.srs").unwrap();
        add(&mut with_gone, "new", "https://a.example/new.srs").unwrap();
        let folder = dir.path().join("rule-sets");
        fs::create_dir_all(&folder).unwrap();
        let id = |name: &str| super::id(&format!("https://a.example/{name}.srs"));
        let file = |name: &str| folder.join(id(name)).with_extension("srs");
        for name in ["kept", "gone", "new"] {
            fs::write(file(name), "x").unwrap();
        }
        // However old a file is, it stays for a day after its set went.
        let note = |since: u64| {
            let states = json!({ id("kept"): { "unused": 1 }, id("gone"): { "unused": since }, id("lost"): {} });
            fs::write(folder.join("state.json"), states.to_string()).unwrap();
        };
        note(now() - 23 * 60 * 60);
        tidy(&t, dir.path()).unwrap();
        assert!(file("gone").exists() && load(dir.path())[&id("new")].unused.is_some());
        // One that is used again starts anew.
        assert!(load(dir.path())[&id("kept")].unused.is_none() && !load(dir.path()).contains_key(&id("lost")));
        note(now() - 25 * 60 * 60);
        tidy(&t, dir.path()).unwrap();
        assert!(file("kept").exists() && !file("gone").exists() && file("new").exists());
        assert!(!load(dir.path()).contains_key(&id("gone")));
    }
}
