//! The app's settings, and the permission a TUN needs.

use crate::kernel::{binary, lock};
use anyhow::{Context, bail};
use core_lib::subscription::write_private;
use serde::{Deserialize, Serialize};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::process::Command;
use std::sync::Mutex;

const FILE: &str = "settings.json";
const SETUID: u32 = 0o4000;

/// Makes root own the kernel and run it as root for administrators.
const AUTHORIZE: &str = r#"on run argv
set kernel to quoted form of item 1 of argv
do shell script "/usr/sbin/chown root:admin " & kernel & " && /bin/chmod 4750 " & kernel with prompt "允许内核以管理员身份运行，用于 TUN 模式。" with administrator privileges
end run"#;

static SETTINGS: Mutex<()> = Mutex::new(());

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub tun: bool,
    pub auto_start: bool,
}

pub fn load(dir: &Path) -> anyhow::Result<Settings> {
    let path = dir.join(FILE);
    if !path.exists() {
        return Ok(Settings::default());
    }
    serde_json::from_slice(&std::fs::read(path)?).context("settings.json 格式错误")
}

pub fn change(dir: &Path, f: impl FnOnce(&mut Settings)) -> anyhow::Result<()> {
    let _settings = lock(&SETTINGS);
    std::fs::create_dir_all(dir)?;
    let mut settings = load(dir)?;
    f(&mut settings);
    write_private(&dir.join(FILE), &serde_json::to_vec_pretty(&settings)?)
}

pub fn is_authorized(dir: &Path) -> bool {
    std::fs::metadata(binary(dir)).is_ok_and(|m| m.uid() == 0 && m.mode() & SETUID != 0)
}

pub fn authorize(dir: &Path) -> anyhow::Result<()> {
    let kernel = binary(dir);
    if !kernel.exists() {
        bail!("没有找到内核：{}", kernel.display());
    }
    let output = Command::new("/usr/bin/osascript").args(["-e", AUTHORIZE]).arg(&kernel).output()?;
    if !is_authorized(dir) {
        let error = String::from_utf8_lossy(&output.stderr);
        // -128 is the user's Cancel.
        if error.contains("-128") {
            bail!("已取消授权");
        }
        bail!("授权失败：{}", error.trim());
    }
    Ok(())
}
