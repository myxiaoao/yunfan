//! Checks generated configs with the sing-box binary.

use crate::config::{self, Built, Skipped};
use crate::delay::TestEntry;
use crate::subscription::{Subscription, write_private};
use anyhow::{Context, Result, bail};
use fancy_regex::Regex;
use serde_json::Value;
use std::path::Path;
use std::process::Command;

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
    let mut skipped = vec![];
    let result = loop {
        let mut built = config::build(template, subscriptions, &skipped)?;
        if let Some(entry) = test {
            config::add_delay_test(&mut built, entry);
        }
        write_private(&candidate, &serde_json::to_vec_pretty(&built.config)?)?;
        let Some(error) = check(binary, &candidate)? else { break Ok(built) };
        match failed_outbound(&error).and_then(|i| built.nodes.get(i)) {
            Some(tag) => skipped.push(Skipped { tag: tag.clone(), reason: error }),
            None => break Err(anyhow::anyhow!("配置无效：{error}")),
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
    let output = Command::new(binary)
        .args(["check", "--disable-color", "-c"])
        .arg(config)
        .output()
        .context("无法运行 sing-box")?;
    if output.status.success() {
        return Ok(None);
    }
    Ok(Some(fatal(&output.stderr)))
}

/// Why the kernel ended, from what it wrote.
pub(crate) fn fatal(stderr: &[u8]) -> String {
    let stderr = String::from_utf8_lossy(stderr);
    let line = stderr.lines().rfind(|l| l.contains("FATAL")).or(stderr.lines().last()).unwrap_or("未知错误");
    line.split_once("] ").map_or(line, |(_, message)| message).to_owned()
}

fn failed_outbound(error: &str) -> Option<usize> {
    let pattern = Regex::new(r"outbounds?\[(\d+)\]").expect("valid pattern");
    pattern.captures(error).ok()??.get(1)?.as_str().parse().ok()
}
