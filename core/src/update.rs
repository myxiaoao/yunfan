//! New releases of the kernel.

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const LATEST: &str = "https://api.github.com/repos/SagerNet/sing-box/releases/latest";
const MAX_SIZE: u64 = 200 << 20;

#[derive(Debug, Clone, PartialEq)]
pub struct Release {
    pub version: String,
    url: String,
    sha256: String,
}

#[derive(Deserialize)]
struct RawRelease {
    tag_name: String,
    assets: Vec<RawAsset>,
}

#[derive(Deserialize)]
struct RawAsset {
    name: String,
    digest: Option<String>,
    browser_download_url: String,
}

/// The latest stable release for this Mac.
pub fn latest() -> Result<Release> {
    let text =
        agent(Duration::from_secs(20)).get(LATEST).call().context("检查更新失败")?.body_mut().read_to_string()?;
    parse(serde_json::from_str(&text)?)
}

fn parse(release: RawRelease) -> Result<Release> {
    let version = release.tag_name.trim_start_matches('v').to_owned();
    let arch = if cfg!(target_arch = "aarch64") { "arm64" } else { "amd64" };
    let name = format!("sing-box-{version}-darwin-{arch}.tar.gz");
    let asset = release.assets.into_iter().find(|a| a.name == name).context("新版本没有适合这台电脑的文件")?;
    let digest = asset.digest.unwrap_or_default();
    let sha256 = digest.strip_prefix("sha256:").context("新版本没有校验值，不能确认文件完整")?;
    Ok(Release { version, sha256: sha256.to_owned(), url: asset.browser_download_url })
}

/// Empty before the first one is installed.
pub fn installed(binary: &Path) -> Result<String> {
    if !binary.exists() {
        return Ok(String::new());
    }
    let output = Command::new(binary).arg("version").output().context("无法运行 sing-box")?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let version = text.lines().next().and_then(|l| l.strip_prefix("sing-box version "));
    Ok(version.context("无法读取内核版本")?.trim().to_owned())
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

/// Downloads a release into the empty folder `dir`; the binary, checked and able to run.
pub fn download(release: &Release, dir: &Path) -> Result<PathBuf> {
    let mut response = agent(Duration::from_secs(600)).get(&release.url).call().context("下载失败")?;
    let bytes = response.body_mut().with_config().limit(MAX_SIZE).read_to_vec().context("下载失败")?;
    unpack(&bytes, &release.sha256, dir)?;
    let binary = dir.join("sing-box");
    let version = installed(&binary)?;
    if version != release.version {
        bail!("下载的内核版本不符：{version}");
    }
    Ok(binary)
}

fn unpack(archive: &[u8], sha256: &str, dir: &Path) -> Result<()> {
    let digest: String = Sha256::digest(archive).iter().map(|b| format!("{b:02x}")).collect();
    if digest != sha256 {
        bail!("下载的文件校验不通过，已放弃");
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
        bail!("解压失败");
    }
    Ok(())
}

fn agent(timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(timeout)).build().into()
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
    fn needs_a_file_with_a_checksum() {
        let arch = if cfg!(target_arch = "aarch64") { "arm64" } else { "amd64" };
        let release = |digest: Option<&str>| RawRelease {
            tag_name: "v1.2.3".into(),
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
        let release = latest().unwrap();
        let binary = download(&release, dir.path()).unwrap();
        assert_eq!(installed(&binary).unwrap(), release.version);
    }
}
