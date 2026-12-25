//! The app's settings, and the permission a TUN needs.

use crate::kernel::{self, binary, lock};
use anyhow::{Context, anyhow, bail};
use core_lib::agent::Access;
use core_lib::lan::{Login, Share};
use core_lib::subscription::write_private;
use core_lib::system_dns::{self, Before};
use core_lib::system_proxy;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::ffi::OsStr;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::process::Command;
use std::sync::Mutex;

const FILE: &str = "settings.json";
const SETUID: u32 = 0o4000;

/// Makes root own the kernel and run it as root for administrators. The question says what that means:
/// this is where everyone comes by.
const AUTHORIZE: &str = r#"on run argv
set kernel to quoted form of item 1 of argv
do shell script "/usr/sbin/chown root:admin " & kernel & " && /bin/chmod 4750 " & kernel with prompt "云帆要让内核以 root 身份运行，TUN 模式和按软件分流需要它。

授权会一直有效，关闭 TUN 也不会收回。在此期间，本机管理员账户下的任何程序都能以 root 身份运行这个内核。可以在“设置 → 内核和节点”中撤销。" with administrator privileges
end run"#;
/// Gives the kernel back to the user.
const REVOKE: &str = r#"on run argv
set kernel to quoted form of item 1 of argv
set owner to quoted form of item 2 of argv
do shell script "/usr/sbin/chown " & owner & ":staff " & kernel & " && /bin/chmod 755 " & kernel with prompt "云帆要撤销内核的 root 权限。" with administrator privileges
end run"#;

static SETTINGS: Mutex<()> = Mutex::new(());

#[derive(Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub tun: bool,
    /// Whether a TUN takes IPv6 too, to refuse it.
    pub block_ipv6: bool,
    /// Whether the system asks a public DNS server while a TUN is there to answer.
    pub public_dns: bool,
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
    /// Whether that includes a summary of what programs connected to.
    pub agent_usage: bool,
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
            block_ipv6: true,
            public_dns: false,
            auto_start: false,
            tray_speed: false,
            system_proxy: false,
            bypass: bypass.map(str::to_owned).to_vec(),
            font: String::new(),
            appearance: "system".to_owned(),
            rule_set_minutes: Some(24 * 60),
            auto_switch: false,
            agent: Access::Off,
            agent_usage: false,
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
const OF_THIS_MAC: [&str; 8] =
    ["tun", "public_dns", "system_proxy", "agent", "agent_usage", "share", "login", "forwards"];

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
    if let Some(port) = held_port(&file) {
        system_proxy::disable(port)?;
        std::fs::remove_file(&file)?;
    }
    Ok(())
}

/// Holds the DNS servers the system had while they are ours, for the same reason.
const DNS_FILE: &str = "system-dns.json";

/// Makes the system's DNS servers follow the setting and whether a TUN is there.
pub fn sync_dns(dir: &Path) -> anyhow::Result<()> {
    let _settings = lock(&SETTINGS);
    let settings = load(dir)?;
    let file = dir.join(DNS_FILE);
    if settings.public_dns && settings.tun && kernel::api().is_ok() {
        let keep = |before: &Before| write_private(&file, &serde_json::to_vec(before)?);
        return system_dns::set_public(&mut held_dns(&file).unwrap_or_default(), keep);
    }
    if let Some(before) = held_dns(&file) {
        system_dns::restore(&before)?;
        std::fs::remove_file(&file)?;
    }
    Ok(())
}

fn held_dns(file: &Path) -> Option<Before> {
    serde_json::from_slice(&std::fs::read(file).ok()?).ok()
}

/// Whether the system asks the router for names, though a TUN is there to answer.
pub fn asks_router(dir: &Path) -> anyhow::Result<bool> {
    let settings = load(dir)?;
    Ok(settings.tun && !settings.public_dns && kernel::api().is_ok() && system_dns::is_local())
}

/// Whether the system's proxy, which should be ours, is another one or off: other programs set it too.
pub fn is_proxy_taken(dir: &Path) -> anyhow::Result<bool> {
    let _settings = lock(&SETTINGS);
    // Without a network the system has no proxy at all.
    if !load(dir)?.system_proxy || kernel::api().is_err() || core_lib::lan::addresses().is_empty() {
        return Ok(false);
    }
    Ok(held_port(&dir.join(PROXY_FILE)).is_some_and(|port| !system_proxy::is_current(port)))
}

fn held_port(file: &Path) -> Option<u16> {
    std::fs::read_to_string(file).ok()?.parse().ok()
}

/// For quitting, which waits for nothing.
pub fn release_system(dir: &Path) {
    let file = dir.join(DNS_FILE);
    if let Some(before) = held_dns(&file) {
        system_dns::restore_detached(&before);
        let _ = std::fs::remove_file(file);
    }
    let file = dir.join(PROXY_FILE);
    if let Some(port) = held_port(&file) {
        let _ = std::fs::remove_file(file);
        system_proxy::disable_detached(port);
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
        bail!("还没有安装内核，请先下载");
    }
    let error = ask_administrator(AUTHORIZE, &[kernel.as_os_str()])?;
    if is_authorized_file(kernel) { Ok(()) } else { Err(refused("授权", &error)) }
}

/// Lets the kernel run only as the user again.
pub fn revoke(dir: &Path) -> anyhow::Result<()> {
    let kernel = binary(dir);
    let owner = std::fs::metadata(dir)?.uid().to_string();
    let error = ask_administrator(REVOKE, &[kernel.as_os_str(), owner.as_ref()])?;
    if is_authorized_file(&kernel) { Err(refused("撤销授权", &error)) } else { Ok(()) }
}

/// Runs a script that asks for the password in the system's own dialog, and gives what it says of errors.
fn ask_administrator(script: &str, args: &[&OsStr]) -> anyhow::Result<String> {
    let output = Command::new("/usr/bin/osascript").args(["-e", script]).args(args).output()?;
    Ok(String::from_utf8_lossy(&output.stderr).trim().to_owned())
}

fn refused(what: &str, error: &str) -> anyhow::Error {
    // -128 is the user's Cancel.
    if error.contains("-128") { anyhow!("已取消{what}") } else { anyhow!("{what}失败：{error}") }
}
