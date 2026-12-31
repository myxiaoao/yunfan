//! New releases of the kernel, and of the app itself.

use crate::delay::{self, TestEntry};
use crate::system_proxy;
use crate::tr;
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const LATEST: &str = "https://api.github.com/repos/SagerNet/sing-box/releases/latest";
/// All of them, for when the latest is not for this app. A few at a time: each is some 350 KB, and an answer of more
/// than 10 MB is not read.
const ALL: &str = "https://api.github.com/repos/SagerNet/sing-box/releases?per_page=10&page=";
const MOST_PAGES: usize = 10;
/// What this version of the app was tested with. The next one may read its config in another way, and a new
/// user would have a kernel that does not start.
const TESTED: &str = "1.14.";
const LATEST_APP: &str = "https://api.github.com/repos/myxiaoao/yunfan/releases/latest";
const MAX_SIZE: u64 = 200 << 20;
const ASK_TIMEOUT: Duration = Duration::from_secs(20);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(600);

#[derive(Debug, Clone, PartialEq)]
pub struct Release {
    pub version: String,
    url: String,
    sha256: String,
}

#[derive(Deserialize)]
struct RawRelease {
    tag_name: String,
    #[serde(default)]
    prerelease: bool,
    assets: Vec<RawAsset>,
}

#[derive(Deserialize)]
struct RawAsset {
    name: String,
    digest: Option<String>,
    browser_download_url: String,
}

/// A new version of the app, and the page that has it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct AppRelease {
    #[serde(rename = "tag_name")]
    pub version: String,
    #[serde(rename = "html_url")]
    pub url: String,
}

/// The ways to what many networks do not reach directly, as GitHub: the system's proxy, the running
/// kernel, and the network itself. An app that Finder opened knows no proxy from its environment.
#[derive(Default)]
pub struct Ways {
    /// Where the running kernel takes downloads, when it has a node for them.
    pub kernel: Option<TestEntry>,
}

impl Ways {
    fn agents(&self, timeout: Duration) -> Vec<ureq::Agent> {
        let direct = ureq::Agent::config_builder().timeout_global(Some(timeout)).build().into();
        self.around(timeout).into_iter().chain([direct]).collect()
    }

    /// All but the direct one.
    pub(crate) fn around(&self, timeout: Duration) -> Vec<ureq::Agent> {
        let config = || ureq::Agent::config_builder().timeout_global(Some(timeout));
        let system = system_proxy::current().and_then(|url| ureq::Proxy::new(&url).ok());
        let system = system.map(|proxy| config().proxy(Some(proxy)).build().into());
        let kernel = self.kernel.as_ref().and_then(|entry| delay::agent(entry, delay::DOWNLOAD, timeout));
        system.into_iter().chain(kernel).collect()
    }

    fn ask<T>(&self, timeout: Duration, f: impl Fn(&ureq::Agent) -> Result<T, ureq::Error>) -> Result<T> {
        first_answer(self.agents(timeout), |agent| f(agent))
    }
}

/// Asks one way after the other, until there is an answer.
fn first_answer<W, T>(ways: Vec<W>, f: impl Fn(&W) -> Result<T, ureq::Error>) -> Result<T> {
    let (mut last, mut is_limited) = (ureq::Error::ConnectionFailed, false);
    for way in &ways {
        match f(way) {
            Ok(answer) => return Ok(answer),
            // What is not there is not there by another way either.
            Err(e @ ureq::Error::StatusCode(404)) => {
                return Err(e).context(tr!("GitHub 上没有这个文件", "GitHub does not have this file"));
            }
            // GitHub counts by address, and many people share that of a node.
            Err(ureq::Error::StatusCode(403 | 429)) => is_limited = true,
            Err(e) => last = e,
        }
    }
    if is_limited {
        bail!(tr!(
            "GitHub 限制了这个出口的请求次数，请换一个节点，或过一小时再试",
            "GitHub limits requests from this exit. Switch to another node, or try again in an hour"
        ));
    }
    Err(last).context(tr!("连不上 GitHub", "Could not reach GitHub"))
}

/// The latest stable release for this Mac among those this app was tested with.
pub fn latest(ways: &Ways) -> Result<Release> {
    let ask = |url: &str| ways.ask(ASK_TIMEOUT, |a| a.get(url).call()?.body_mut().read_to_string());
    let latest: RawRelease = serde_json::from_str(&ask(LATEST)?)?;
    if version_of(&latest).starts_with(TESTED) {
        return parse(latest);
    }
    let page = |number: usize| Ok(serde_json::from_str(&ask(&format!("{ALL}{number}"))?)?);
    parse(newest_tested(page)?.context(tr!(
        "没有找到云帆支持的内核版本，请先更新云帆",
        "No kernel version that Yunfan supports was found. Update Yunfan first"
    ))?)
}

/// The newest of the first page that has one, as they are listed from the newest on.
fn newest_tested(page: impl Fn(usize) -> Result<Vec<RawRelease>>) -> Result<Option<RawRelease>> {
    for number in 1..=MOST_PAGES {
        let all = page(number)?;
        let is_last = all.is_empty();
        let found = tested(all);
        if found.is_some() || is_last {
            return Ok(found);
        }
    }
    Ok(None)
}

fn version_of(release: &RawRelease) -> &str {
    release.tag_name.trim_start_matches('v')
}

fn tested(all: Vec<RawRelease>) -> Option<RawRelease> {
    let is_tested = |r: &RawRelease| !r.prerelease && version_of(r).starts_with(TESTED);
    let newest = |a: RawRelease, b: RawRelease| if is_newer(version_of(&b), version_of(&a)) { b } else { a };
    all.into_iter().filter(is_tested).reduce(newest)
}

/// The latest version of the app, when it is newer than `installed`.
pub fn latest_app(ways: &Ways, installed: &str) -> Result<Option<AppRelease>> {
    let text = ways.ask(ASK_TIMEOUT, |a| a.get(LATEST_APP).call()?.body_mut().read_to_string())?;
    let mut release: AppRelease = serde_json::from_str(&text)?;
    release.version = release.version.trim_start_matches('v').to_owned();
    Ok(Some(release).filter(|r| is_newer(&r.version, installed)))
}

fn parse(release: RawRelease) -> Result<Release> {
    let version = version_of(&release).to_owned();
    let arch = if cfg!(target_arch = "aarch64") { "arm64" } else { "amd64" };
    let name = format!("sing-box-{version}-darwin-{arch}.tar.gz");
    let asset = release
        .assets
        .into_iter()
        .find(|a| a.name == name)
        .context(tr!("新版本没有适合这台电脑的文件", "The new version has no file for this Mac"))?;
    let digest = asset.digest.unwrap_or_default();
    let sha256 = digest.strip_prefix("sha256:").context(tr!(
        "新版本没有校验值，不能确认文件完整",
        "The new version has no checksum, so the file cannot be verified"
    ))?;
    Ok(Release { version, sha256: sha256.to_owned(), url: asset.browser_download_url })
}

/// Empty before the first one is installed.
pub fn installed(binary: &Path) -> Result<String> {
    if !binary.exists() {
        return Ok(String::new());
    }
    let output =
        Command::new(binary).arg("version").output().context(tr!("无法运行 sing-box", "Could not run sing-box"))?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let version = text.lines().next().and_then(|l| l.strip_prefix("sing-box version "));
    Ok(version.context(tr!("无法读取内核版本", "Could not read the kernel version"))?.trim().to_owned())
}

pub fn is_newer(version: &str, than: &str) -> bool {
    let numbers = |v: &str| -> Vec<u32> {
        v.split('-').next().unwrap_or_default().split('.').map(|n| n.parse().unwrap_or(0)).collect()
    };
    match numbers(version).cmp(&numbers(than)) {
        // 1.15.0 comes after 1.15.0-beta.1.
        std::cmp::Ordering::Equal => than.contains('-') && !version.contains('-'),
        order => order.is_gt(),
    }
}

/// Downloads a release into the empty folder `dir`; the binary, checked and able to run. `progress` hears
/// how many bytes there are, of how many.
pub fn download(release: &Release, dir: &Path, ways: &Ways, progress: impl Fn(u64, u64)) -> Result<PathBuf> {
    let bytes = ways.ask(DOWNLOAD_TIMEOUT, |a| {
        let mut response = a.get(&release.url).call()?;
        let total = response.body().content_length().unwrap_or(0);
        let mut reader = response.body_mut().with_config().limit(MAX_SIZE).reader();
        let (mut bytes, mut part) = (vec![], vec![0; 64 << 10]);
        loop {
            match reader.read(&mut part)? {
                0 => return Ok(bytes),
                n => bytes.extend_from_slice(&part[..n]),
            }
            progress(bytes.len() as u64, total);
        }
    })?;
    unpack(&bytes, &release.sha256, dir)?;
    let binary = dir.join("sing-box");
    let version = installed(&binary)?;
    if version != release.version {
        bail!(tr!("下载的内核版本不符：{version}", "The downloaded kernel has another version: {version}"));
    }
    Ok(binary)
}

fn unpack(archive: &[u8], sha256: &str, dir: &Path) -> Result<()> {
    let digest: String = Sha256::digest(archive).iter().map(|b| format!("{b:02x}")).collect();
    if digest != sha256 {
        bail!(tr!("下载的文件校验不通过，已放弃", "The downloaded file did not pass verification and was discarded"));
    }
    let file = dir.join("sing-box.tar.gz");
    fs::write(&file, archive)?;
    let status = Command::new("/usr/bin/tar")
        .args(["-xzf"])
        .arg(&file)
        .arg("-C")
        .arg(dir)
        .args(["--strip-components", "1"])
        .status()?;
    fs::remove_file(&file)?;
    if !status.success() {
        bail!(tr!("解压失败", "Could not unpack it"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions() {
        assert!(is_newer("1.14.12", "1.14.9"));
        assert!(is_newer("1.15.0", "1.15.0-beta.5"));
        // Any is newer than none.
        assert!(is_newer("1.14.11", &installed(Path::new("/nowhere/sing-box")).unwrap()));
        assert!(!is_newer("1.14.11", "1.14.11"));
        assert!(!is_newer("1.14.11", "1.15.0-beta.5"));
    }

    #[test]
    fn asks_another_way_unless_that_would_hear_the_same() {
        use ureq::Error::{ConnectionFailed, StatusCode};
        let ask = |answers: &[Option<u16>]| {
            let asked = std::cell::Cell::new(0);
            let result = first_answer(answers.to_vec(), |status| {
                asked.set(asked.get() + 1);
                match status {
                    Some(200) => Ok(()),
                    Some(status) => Err(StatusCode(*status)),
                    None => Err(ConnectionFailed),
                }
            });
            (result.map_err(|e| e.to_string()), asked.get())
        };
        assert_eq!(ask(&[None, Some(403), Some(200)]), (Ok(()), 3));
        assert_eq!(ask(&[Some(404), Some(200)]).1, 1);
        // The limit is what the user can do something about.
        assert!(ask(&[Some(403), None]).0.unwrap_err().contains("限制"));
        assert!(ask(&[None, None]).0.unwrap_err().contains("连不上"));
    }

    #[test]
    fn takes_the_newest_that_was_tested() {
        let release = |tag: &str, prerelease| RawRelease { tag_name: tag.into(), prerelease, assets: vec![] };
        let own = |minor: &str| format!("v{TESTED}{minor}");
        let all = vec![
            release("v9.0.0", false),
            release(&own("9"), false),
            release(&own("12-beta.1"), true),
            release(&own("11"), false),
        ];
        assert_eq!(tested(all).unwrap().tag_name, own("11"));
        assert!(tested(vec![release("v9.0.0", false)]).is_none());
        // On a later page, and no further than that; or on none at all.
        let asked = std::cell::Cell::new(0);
        let find = |has: usize| {
            newest_tested(|number| {
                asked.set(number);
                Ok(match number {
                    _ if number == has => vec![release(&own("11"), false)],
                    4.. => vec![],
                    _ => vec![release("v9.0.0", false)],
                })
            })
        };
        assert_eq!((find(3).unwrap().unwrap().tag_name, asked.get()), (own("11"), 3));
        assert!(find(9).unwrap().is_none() && asked.get() == 4);
    }

    /// Asks GitHub as it will be once the latest is not for this app: its answers have to be small enough.
    #[test]
    #[ignore]
    fn finds_one_among_all() {
        let ask = |number| {
            let url = format!("{ALL}{number}");
            let text = Ways::default().ask(ASK_TIMEOUT, |a| a.get(&url).call()?.body_mut().read_to_string())?;
            Ok(serde_json::from_str(&text)?)
        };
        assert!(version_of(&newest_tested(ask).unwrap().unwrap()).starts_with(TESTED));
        assert_eq!(ask(MOST_PAGES).unwrap().len(), 10);
    }

    #[test]
    fn needs_a_file_with_a_checksum() {
        let arch = if cfg!(target_arch = "aarch64") { "arm64" } else { "amd64" };
        let release = |digest: Option<&str>| RawRelease {
            tag_name: "v1.2.3".into(),
            prerelease: false,
            assets: vec![RawAsset {
                name: format!("sing-box-1.2.3-darwin-{arch}.tar.gz"),
                digest: digest.map(str::to_owned),
                browser_download_url: "https://x.example".into(),
            }],
        };
        assert_eq!(parse(release(Some("sha256:ab"))).unwrap().sha256, "ab");
        assert!(parse(release(None)).is_err());
    }

    #[test]
    fn refuses_a_changed_archive() {
        let dir = tempfile::tempdir().unwrap();
        assert!(unpack(b"changed", &"0".repeat(64), dir.path()).unwrap_err().to_string().contains("校验"));
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    /// Downloads the real release.
    #[test]
    #[ignore]
    fn downloads_the_latest() {
        let dir = tempfile::tempdir().unwrap();
        let seen = std::sync::Mutex::new((0, 0));
        let ways = Ways::default();
        let release = latest(&ways).unwrap();
        let binary = download(&release, dir.path(), &ways, |done, of| *seen.lock().unwrap() = (done, of)).unwrap();
        let (done, of) = *seen.lock().unwrap();
        assert!(done > 0 && done == of);
        assert_eq!(installed(&binary).unwrap(), release.version);
    }
}
