//! The app's settings, and the permission a TUN needs.

use crate::kernel::{self, binary, lock};
use anyhow::{Context, bail};
use core_lib::agent::Access;
use core_lib::lan::{Login, Share};
use core_lib::subscription::write_private;
use core_lib::system_proxy;
use serde::{Deserialize, Serialize};
use serde_json::Value;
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

#[derive(Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub tun: bool,
    pub auto_start: bool,
    pub tray_speed: bool,
    pub system_proxy: bool,
    /// Hosts that programs reach without the system proxy.
    pub bypass: Vec<String>,
    /// A font family, or empty for the system's.
    pub font: String,
    /// `system`, `light` or `dark`.
    pub appearance: String,
    /// Minutes between the downloads of the rule sets; `None` downloads by hand only.
    pub rule_set_minutes: Option<u64>,
    /// Whether an automatic group takes over from a node that does not answer.
    pub auto_switch: bool,
    /// What other programs may ask of the app.
    pub agent: Access,
    /// What other devices of the network may use.
    pub share: Share,
    /// What the proxy port asks other devices for; `None` lets all in.
    pub login: Option<Login>,
    /// Whether the app made the system pass on their traffic, which it then undoes.
    pub forwards: bool,
}

impl Default for Settings {
    fn default() -> Self {
        let bypass = ["127.0.0.1/8", "10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16", "localhost", "*.local"];
        Self {
            tun: false,
            auto_start: false,
            tray_speed: false,
            system_proxy: false,
            bypass: bypass.map(str::to_owned).to_vec(),
            font: String::new(),
            appearance: "system".to_owned(),
            rule_set_minutes: Some(24 * 60),
            auto_switch: false,
            agent: Access::Off,
            share: Share::Off,
            login: None,
            forwards: false,
        }
    }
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

/// The settings that need a permission, give one or change the system, which stay as they are when
/// others come from a backup.
const OF_THIS_MAC: [&str; 6] = ["tun", "system_proxy", "agent", "share", "login", "forwards"];

/// What a backup keeps.
pub fn preferences(dir: &Path) -> anyhow::Result<Value> {
    let mut settings = serde_json::to_value(load(dir)?)?;
    if let Some(fields) = settings.as_object_mut() {
        fields.retain(|key, _| !OF_THIS_MAC.contains(&key.as_str()));
    }
    Ok(settings)
}

/// Takes over what a backup kept.
pub fn restore(dir: &Path, preferences: &Value) -> anyhow::Result<()> {
    let mut all = serde_json::to_value(load(dir)?)?;
    let kept = preferences.as_object().into_iter().flatten().filter(|(key, _)| !OF_THIS_MAC.contains(&key.as_str()));
    kept.for_each(|(key, value)| all[key] = value.clone());
    let settings: Settings = serde_json::from_value(all).context("备份中的设置格式错误")?;
    change(dir, |s| *s = settings)
}

/// Holds the port while the system's proxy is ours, so an app that was killed can undo it later.
const PROXY_FILE: &str = "system-proxy";

/// Makes the system's proxy follow the setting and whether the kernel runs.
pub fn sync_proxy(dir: &Path) -> anyhow::Result<()> {
    let _settings = lock(&SETTINGS);
    let settings = load(dir)?;
    let file = dir.join(PROXY_FILE);
    if settings.system_proxy && kernel::api().is_ok() {
        let port = kernel::port(dir)?;
        write_private(&file, port.to_string().as_bytes())?;
        return system_proxy::enable(port, &settings.bypass);
    }
    if let Some(port) = std::fs::read_to_string(&file).ok().and_then(|t| t.parse().ok()) {
        system_proxy::disable(port)?;
        std::fs::remove_file(&file)?;
    }
    Ok(())
}

/// For quitting, which waits for nothing.
pub fn release_proxy(dir: &Path) {
    if std::fs::remove_file(dir.join(PROXY_FILE)).is_ok() {
        system_proxy::disable_detached();
    }
}

pub fn is_authorized(dir: &Path) -> bool {
    is_authorized_file(&binary(dir))
}

fn is_authorized_file(kernel: &Path) -> bool {
    std::fs::metadata(kernel).is_ok_and(|m| m.uid() == 0 && m.mode() & SETUID != 0)
}

pub fn authorize(dir: &Path) -> anyhow::Result<()> {
    authorize_file(&binary(dir))
}

pub fn authorize_file(kernel: &Path) -> anyhow::Result<()> {
    if !kernel.exists() {
        bail!("没有找到内核：{}", kernel.display());
    }
    let output = Command::new("/usr/bin/osascript").args(["-e", AUTHORIZE]).arg(kernel).output()?;
    if !is_authorized_file(kernel) {
        let error = String::from_utf8_lossy(&output.stderr);
        // -128 is the user's Cancel.
        if error.contains("-128") {
            bail!("已取消授权");
        }
        bail!("授权失败：{}", error.trim());
    }
    Ok(())
}
