//! Checks generated configs with the sing-box binary.

use crate::config::{self, Built, Skipped};
use crate::delay::TestEntry;
use crate::parse::Node;
use crate::subscription::{Store, Subscription, write_private};
use crate::tr;
use anyhow::{Context, Result, bail};
use fancy_regex::Regex;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};

/// Why the kernel refused nodes, by what they are, as long as it is the same file: each is asked about once.
/// A subscription can have many of a kind.
static REFUSED: Mutex<Option<(Stamp, HashMap<String, String>)>> = Mutex::new(None);
type Stamp = (PathBuf, Option<SystemTime>);
/// A big config takes a second. One that waits for something would keep all changes waiting too.
const CHECK_TIMEOUT: Duration = Duration::from_secs(60);

/// Calls `f` with what this kernel refused so far.
fn refused<R>(binary: &Path, f: impl FnOnce(&mut HashMap<String, String>) -> R) -> R {
    let stamp = (binary.to_owned(), std::fs::metadata(binary).and_then(|m| m.modified()).ok());
    let mut all = REFUSED.lock().unwrap_or_else(PoisonError::into_inner);
    if all.as_ref().is_none_or(|(of, _)| *of != stamp) {
        *all = Some((stamp, HashMap::new()));
    }
    f(&mut all.get_or_insert_default().1)
}

/// A node without the name it has here.
fn what_is(outbound: &Value) -> String {
    let mut outbound = outbound.clone();
    outbound.as_object_mut().map(|o| o.shift_remove("tag"));
    outbound.to_string()
}

/// The config of a template, as it is written, without asking the kernel.
pub fn render(
    template: &Value,
    subscriptions: &[Subscription],
    skipped: &[Skipped],
    test: Option<&TestEntry>,
) -> Result<(Built, Vec<u8>)> {
    let mut built = config::build(template, subscriptions, skipped)?;
    if let Some(entry) = test {
        config::add_delay_test(&mut built, entry);
    }
    let bytes = serde_json::to_vec_pretty(&built.config)?;
    Ok((built, bytes))
}

/// Why the kernel takes none of these nodes, or `None` when it takes one. `file` is only for this.
pub fn refuses_all(binary: &Path, nodes: &[Node], file: &Path) -> Result<Option<String>> {
    let template = json!({ "outbounds": [{ "type": "direct", "tag": "DIRECT" }] });
    let mut store = Store::default();
    store.add("A", "https://a.example")?.nodes = nodes.to_vec();
    let (built, skipped) = write_config(binary, &template, &store.subscriptions, None, file)?;
    std::fs::remove_file(file)?;
    Ok(if built.nodes.is_empty() { skipped.into_iter().next().map(|s| s.reason) } else { None })
}

/// Writes a config the kernel accepts to `path`.
///
/// One invalid node makes sing-box refuse the whole file, so a node it complains about is left
/// out and returned with the reason. Any other error is the template's and fails.
pub fn write_config(
    binary: &Path,
    template: &Value,
    subscriptions: &[Subscription],
    test: Option<&TestEntry>,
    path: &Path,
) -> Result<(Built, Vec<Skipped>)> {
    let candidate = path.with_extension("candidate.json");
    let mut skipped: Vec<Skipped> = vec![];
    let result = loop {
        let (built, bytes) = render(template, subscriptions, &skipped, test)?;
        let known: Vec<Skipped> = refused(binary, |known| {
            let outbounds = built.config["outbounds"].as_array().into_iter().flatten();
            let why = |(tag, outbound): (&String, _)| {
                Some(Skipped { tag: tag.clone(), reason: known.get(&what_is(outbound))?.clone() })
            };
            built.nodes.iter().zip(outbounds).filter_map(why).collect()
        });
        if !known.is_empty() {
            skipped.extend(known);
            continue;
        }
        write_private(&candidate, &bytes)?;
        let Some(error) = check(binary, &candidate)? else { break Ok(built) };
        let failed = failed_outbound(&error);
        match failed.and_then(|i| Some((i, config::node_at(&built.config, built.nodes.len(), i)?))) {
            Some((i, node)) if i == node => {
                drop(refused(binary, |known| known.insert(what_is(&built.config["outbounds"][i]), error)));
            }
            Some((_, node)) => skipped.push(Skipped { tag: built.nodes[node].clone(), reason: error }),
            None => break Err(anyhow::anyhow!(tr!("配置无效：{error}", "Invalid config: {error}"))),
        }
    };
    match result {
        Ok(built) => {
            std::fs::rename(&candidate, path)?;
            Ok((built, skipped))
        }
        Err(e) => {
            let _ = std::fs::remove_file(&candidate);
            bail!(e)
        }
    }
}

/// `None` when the config is valid.
pub fn check(binary: &Path, config: &Path) -> Result<Option<String>> {
    let mut command = Command::new(binary);
    command.args(["check", "--disable-color", "-c"]).arg(config).stdout(Stdio::null()).stderr(Stdio::piped());
    let mut check = command.spawn().context(tr!("无法运行 sing-box", "Could not run sing-box"))?;
    let mut stderr = check.stderr.take();
    let said = std::thread::spawn(move || {
        let mut said = vec![];
        let _ = stderr.as_mut().map(|s| s.read_to_end(&mut said));
        said
    });
    let start = Instant::now();
    let status = loop {
        if let Some(status) = check.try_wait()? {
            break status;
        }
        if start.elapsed() > CHECK_TIMEOUT {
            let _ = check.kill();
            let _ = check.wait();
            bail!(tr!("内核检查配置超时", "The kernel took too long to check the config"));
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    if status.success() {
        return Ok(None);
    }
    Ok(Some(fatal(&said.join().unwrap_or_default())))
}

/// Why the kernel ended, from what it wrote.
pub(crate) fn fatal(stderr: &[u8]) -> String {
    let stderr = String::from_utf8_lossy(stderr);
    let line = stderr.lines().rfind(|l| l.contains("FATAL")).or(stderr.lines().last());
    let Some(line) = line else { return tr!("未知错误", "Unknown error") };
    line.split_once("] ").map_or(line, |(_, message)| message).to_owned()
}

fn failed_outbound(error: &str) -> Option<usize> {
    let pattern = Regex::new(r"outbounds?\[(\d+)\]").expect("valid pattern");
    pattern.captures(error).ok()??.get(1)?.as_str().parse().ok()
}
