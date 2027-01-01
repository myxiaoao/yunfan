//! The app's settings, and the permission a TUN needs.

use crate::changes;
use crate::gateway;
use crate::journal;
use crate::kernel::{self, binary, lock};
use anyhow::{Context, anyhow, bail};
use core_lib::agent::{Access, RELEASE};
use core_lib::lan::{Login, Share};
use core_lib::language::Choice;
use core_lib::subscription::write_private;
use core_lib::tailscale::Only;
use core_lib::tr;
use core_lib::{system_dns, system_proxy, takeover};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Mutex;

pub const FILE: &str = "settings.json";
const SETUID: u32 = 0o4000;

/// Makes root own the kernel and run it as root for administrators.
const AUTHORIZE: &str = r#"on run argv
set kernel to quoted form of item 1 of argv
do shell script "/usr/sbin/chown root:admin " & kernel & " && /bin/chmod 4750 " & kernel with prompt (item 2 of argv) with administrator privileges
end run"#;
/// Gives the kernel back to the user, and what only root could open of what it wrote.
const REVOKE: &str = r#"on run argv
set kernel to quoted form of item 1 of argv
set owner to quoted form of item 2 of argv
set keys to quoted form of item 4 of argv
do shell script "/usr/sbin/chown " & owner & ":staff " & kernel & " && /bin/chmod 755 " & kernel & " && if [ -d " & keys & " ]; then /usr/sbin/chown -R -P " & owner & ":staff " & keys & "; fi" with prompt (item 3 of argv) with administrator privileges
end run"#;

static SETTINGS: Mutex<()> = Mutex::new(());

#[derive(Clone, Debug, Serialize, Deserialize)]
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
    pub language: Choice,
    /// Minutes between the downloads of the rule sets; `None` downloads by hand only.
    pub rule_set_minutes: Option<u64>,
    /// Whether an automatic group takes over from a node that does not answer.
    pub auto_switch: bool,
    /// Whether the delay of a node counts the time to connect, as in most other apps.
    pub delay_connects: bool,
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
    /// Whether this Mac stays awake while it is a gateway and has power.
    pub keep_awake: bool,
    /// Whether the kernel is in the user's Tailscale network.
    pub tailscale: bool,
    /// Who runs that, or empty for Tailscale itself.
    pub tailscale_server: String,
    /// Whether to use the networks that its devices share.
    pub tailscale_routes: bool,
    /// The ports of this Mac that its devices may connect to.
    pub tailscale_ports: Vec<u16>,
    /// The only devices that may, for some of these.
    pub tailscale_only: Only,
    /// Those the user does not want to hear of.
    pub tailscale_ignored: Vec<u16>,
    /// The networks around this Mac that its devices may reach through it.
    pub tailscale_networks: Vec<String>,
    /// Whether they may go to the internet through it.
    pub tailscale_exit: bool,
    /// The network all this is for, as its server and its name; empty before the first login.
    pub tailscale_network: String,
    /// The last one this Mac was in, also after it left: what the user chose for single devices is for that.
    pub tailscale_last: String,
    /// The same for the networks this Mac was in before: nobody of another is to get in by it.
    pub tailscale_others: BTreeMap<String, Grants>,
    /// The addresses of the devices that are no news; `None` before the first look at the network.
    pub tailscale_known: Option<Vec<String>>,
    /// Where they reach this Mac without a relay; `None` for any port that is free. It is for the router here, in
    /// whatever network of Tailscale this Mac is.
    pub tailscale_direct_port: Option<u16>,
    /// Whether this Mac stays awake while they may need it and it has power.
    pub tailscale_awake: bool,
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
            language: Choice::System,
            rule_set_minutes: Some(24 * 60),
            auto_switch: false,
            delay_connects: false,
            agent: Access::Off,
            agent_usage: false,
            share: Share::Off,
            login: None,
            keep_awake: true,
            forwards: false,
            tailscale: false,
            tailscale_server: String::new(),
            tailscale_routes: false,
            tailscale_ports: vec![],
            tailscale_only: Only::new(),
            tailscale_ignored: vec![],
            tailscale_networks: vec![],
            tailscale_exit: false,
            tailscale_network: String::new(),
            tailscale_last: String::new(),
            tailscale_others: BTreeMap::new(),
            tailscale_known: None,
            tailscale_direct_port: None,
            tailscale_awake: true,
        }
    }
}

/// What the devices of a Tailscale network may use here.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Grants {
    ports: Vec<u16>,
    only: Only,
    ignored: Vec<u16>,
    networks: Vec<String>,
    exit: bool,
}

impl Settings {
    /// Swaps what the devices may use for this.
    fn grant(&mut self, grants: Grants) -> Grants {
        Grants {
            ports: std::mem::replace(&mut self.tailscale_ports, grants.ports),
            only: std::mem::replace(&mut self.tailscale_only, grants.only),
            ignored: std::mem::replace(&mut self.tailscale_ignored, grants.ignored),
            networks: std::mem::replace(&mut self.tailscale_networks, grants.networks),
            exit: std::mem::replace(&mut self.tailscale_exit, grants.exit),
        }
    }

    /// Puts away what the devices of the network may use, for when this Mac is back in it.
    pub fn leave_tailnet(&mut self) {
        self.tailscale_known = None;
        let network = std::mem::take(&mut self.tailscale_network);
        // Set before the first login, it is for the network to come.
        if !network.is_empty() {
            let grants = self.grant(Grants::default());
            if grants != Grants::default() {
                self.tailscale_others.insert(network, grants);
            }
        }
    }

    /// Notes the network this Mac is in, with what was put away for it. Whether it is a new one after another.
    pub fn enter_tailnet(&mut self, network: &str) -> bool {
        if self.tailscale_network == network {
            return false;
        }
        // One without a name so far, of the same server, has one now.
        if !(self.tailscale_network.ends_with(' ') && network.starts_with(&self.tailscale_network)) {
            self.leave_tailnet();
        }
        network.clone_into(&mut self.tailscale_network);
        if let Some(before) = self.tailscale_others.remove(network) {
            let now = self.grant(before);
            if now != Grants::default() {
                self.grant(now);
            }
        }
        let last = std::mem::replace(&mut self.tailscale_last, network.to_owned());
        !last.is_empty() && last != network && !(last.ends_with(' ') && network.starts_with(&last))
    }

    /// Whether devices of the Tailscale network use this Mac for something.
    pub fn serves_tailnet(&self) -> bool {
        let is_used = !self.tailscale_ports.is_empty() || !self.tailscale_networks.is_empty() || self.tailscale_exit;
        self.tailscale && is_used
    }
}

pub fn load(dir: &Path) -> anyhow::Result<Settings> {
    let path = dir.join(FILE);
    if !path.exists() {
        return Ok(Settings::default());
    }
    serde_json::from_slice(&std::fs::read(path)?).context(tr!("settings.json 格式错误", "settings.json is damaged"))
}

pub fn change(dir: &Path, f: impl FnOnce(&mut Settings)) -> anyhow::Result<()> {
    let _settings = lock(&SETTINGS);
    std::fs::create_dir_all(dir)?;
    let before = load(dir)?;
    let mut settings = before.clone();
    f(&mut settings);
    write_private(&dir.join(FILE), &serde_json::to_vec_pretty(&settings)?)?;
    changes::between(&before, &settings).iter().for_each(|what| journal::info(what));
    follow(dir, &before, &settings);
    Ok(())
}

/// Does what goes along with a change of the settings, whoever made it: the settings page, a backup that is restored,
/// or a change that is undone. What the kernel follows is for [`put_to_use`].
fn follow(dir: &Path, before: &Settings, now: &Settings) {
    if now.language != before.language {
        now.language.apply();
    }
    if now.delay_connects != before.delay_connects {
        // They count something else.
        kernel::forget_delays();
    }
    if (now.keep_awake, now.tailscale_awake) != (before.keep_awake, before.tailscale_awake) {
        gateway::note_settings(dir);
        gateway::keep_awake(kernel::is_wanted());
    }
}

/// Changes what the kernel follows, or leaves it as it was when the kernel does not go on with it.
pub fn put_to_use(dir: &Path, f: impl FnOnce(&mut Settings)) -> anyhow::Result<()> {
    let mut both = None;
    change(dir, |s| {
        let before = s.clone();
        f(s);
        both = Some((before, s.clone()));
    })?;
    kernel::apply(dir).inspect_err(|_| {
        let back = both.map_or(Ok(()), |(before, after)| change_back(dir, &before, &after));
        // It was read for the config that did not come to be.
        gateway::note_settings(dir);
        drop(journal::failed(&tr!("设置没有改回去", "The settings could not be changed back"), back));
    })
}

/// Undoes one change, and leaves what others changed since.
fn change_back(dir: &Path, before: &Settings, after: &Settings) -> anyhow::Result<()> {
    let (before, after) = (serde_json::to_value(before)?, serde_json::to_value(after)?);
    let mut now = serde_json::to_value(load(dir)?)?;
    let changed = before.as_object().into_iter().flatten().filter(|(key, value)| after[key.as_str()] != **value);
    changed.for_each(|(key, value)| now[key] = value.clone());
    let settings: Settings = serde_json::from_value(now)?;
    change(dir, |s| *s = settings)
}

/// The settings that go into a backup and come from one. Those that need a permission, give one or change the system
/// are not among them: they are for this Mac, and somebody else may have made the file.
const PREFERENCES: [&str; 11] = [
    "block_ipv6",
    "auto_start",
    "tray_speed",
    "bypass",
    "font",
    "appearance",
    "language",
    "rule_set_minutes",
    "auto_switch",
    "delay_connects",
    "keep_awake",
];

/// What a backup keeps.
pub fn preferences(dir: &Path) -> anyhow::Result<Value> {
    let mut settings = serde_json::to_value(load(dir)?)?;
    if let Some(fields) = settings.as_object_mut() {
        fields.retain(|key, _| PREFERENCES.contains(&key.as_str()));
    }
    Ok(settings)
}

/// Takes over what a backup kept.
pub fn restore(dir: &Path, preferences: &Value) -> anyhow::Result<()> {
    let mut all = serde_json::to_value(load(dir)?)?;
    let kept = preferences.as_object().into_iter().flatten().filter(|(key, _)| PREFERENCES.contains(&key.as_str()));
    kept.for_each(|(key, value)| all[key] = value.clone());
    let settings: Settings =
        serde_json::from_value(all).context(tr!("备份中的设置格式错误", "The settings in the backup are damaged"))?;
    change(dir, |s| *s = settings)
}

/// Makes the system's proxy follow the setting and whether the kernel runs.
pub fn sync_proxy(dir: &Path) -> anyhow::Result<()> {
    let _settings = lock(&SETTINGS);
    // Without a kernel nothing depends on the settings, which may be damaged: a proxy that is left cuts programs off.
    if kernel::api().is_ok() {
        let settings = load(dir)?;
        if settings.system_proxy {
            return takeover::take_proxy(dir, kernel::port(dir)?, &settings.bypass);
        }
    }
    if takeover::is_taken(dir) { takeover::give_back_proxy(dir) } else { Ok(()) }
}

/// Makes the system's DNS servers follow the setting and whether a TUN is there.
pub fn sync_dns(dir: &Path) -> anyhow::Result<()> {
    let _settings = lock(&SETTINGS);
    if kernel::api().is_ok() {
        let settings = load(dir)?;
        if settings.public_dns && settings.tun {
            return takeover::take_dns(dir);
        }
    }
    if takeover::is_taken(dir) { takeover::give_back_dns(dir) } else { Ok(()) }
}

/// Has the system look names up anew under a TUN that just came: what it was told before leads blocked sites
/// astray. It takes a moment, and nobody waits for it.
pub fn forget_names(dir: &Path) {
    let dir = dir.to_owned();
    std::thread::spawn(move || {
        if load(&dir).is_ok_and(|s| s.tun) {
            let what = tr!("没有清除系统的 DNS 缓存", "The DNS cache of macOS was not cleared");
            let _ = journal::failed(&what, takeover::forget_names(&dir));
        }
    });
}

/// Whether the system asks the router for names, though a TUN is there to answer. A network that is new to this
/// Mac first gets the public server, when the user wants that.
pub fn asks_router(dir: &Path) -> anyhow::Result<bool> {
    let _settings = lock(&SETTINGS);
    let settings = load(dir)?;
    if !settings.tun || kernel::api().is_err() || !system_dns::is_local() {
        return Ok(false);
    }
    // One this Mac has only since. What the user set themselves meanwhile stays.
    if settings.public_dns && takeover::take_new_dns(dir)? {
        return Ok(system_dns::is_local());
    }
    Ok(true)
}

/// Whether the system's proxy, which should be ours, is another one or off: other programs set it too.
pub fn is_proxy_taken(dir: &Path) -> anyhow::Result<bool> {
    let _settings = lock(&SETTINGS);
    // Without a network the system has no proxy at all.
    if !load(dir)?.system_proxy || kernel::api().is_err() || core_lib::lan::addresses().is_empty() {
        return Ok(false);
    }
    let Some(port) = takeover::proxy_port(dir).filter(|port| !system_proxy::is_current(*port)) else {
        return Ok(false);
    };
    // A network adapter that came since has none yet, which is nobody's doing.
    Ok(!(takeover::take_new_proxy(dir)? && system_proxy::is_current(port)))
}

/// For quitting, which waits for nothing: the command that comes with the app goes on after it. What does not
/// come to its end is made up for at the next start.
pub fn release_system(dir: &Path) {
    if !takeover::is_taken(dir) {
        return;
    }
    let helper = crate::agent::bundled("Helpers/yunfan").and_then(|tool| {
        let mut helper = Command::new(tool);
        helper.arg(RELEASE).arg(dir).arg(std::process::id().to_string());
        Ok(helper.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?)
    });
    if helper.is_err() {
        let _ = journal::failed(
            &tr!("没有恢复系统的网络设置", "The network settings of macOS were not restored"),
            takeover::give_back_after(dir, std::process::id()),
        );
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
        bail!(tr!("还没有安装内核，请先下载", "There is no kernel yet. Download it first"));
    }
    // Only administrators may run it then, and another user would have no kernel at all.
    if !is_administrator() {
        bail!(tr!(
            "授权后只有管理员账户能运行内核，现在登录的不是管理员账户，所以不能授权",
            "Only administrators may run the kernel once it has the permission, and this account is not one of them"
        ));
    }
    // It says what that means: this is where everyone comes by.
    let question = tr!(
        "云帆要让内核以 root 身份运行，TUN 模式和按软件分流需要它。\n\n授权会一直有效，关闭 TUN 也不会收回。在此期间，本机管理员账户下的任何程序都能以 root 身份运行这个内核。可以在“设置 → 内核和节点”中撤销。",
        "Yunfan wants the kernel to run as root, which TUN mode and rules by app need.\n\nThe permission lasts, also when TUN is turned off. Until you revoke it, any program under an administrator account of this Mac can run this kernel as root. You can do that in “Settings → Kernel & Nodes”."
    );
    let error = ask_administrator(AUTHORIZE, &[kernel.as_os_str(), question.as_ref()])?;
    if is_authorized_file(kernel) { Ok(()) } else { Err(refused(&tr!("授权", "Authorization"), &error)) }
}

/// Whether this user is one. Also `true` when the system does not say.
fn is_administrator() -> bool {
    let groups = Command::new("/usr/bin/id").arg("-Gn").output();
    let groups = groups.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    groups.trim().is_empty() || groups.split_whitespace().any(|group| group == "admin")
}

/// Lets the kernel run only as the user again.
pub fn revoke(dir: &Path) -> anyhow::Result<()> {
    let kernel = binary(dir);
    let owner = std::fs::metadata(dir)?.uid().to_string();
    let question = tr!("云帆要撤销内核的 root 权限。", "Yunfan wants to take the root permission of the kernel back.");
    let keys = dir.join(core_lib::tailscale::FOLDER);
    let error = ask_administrator(REVOKE, &[kernel.as_os_str(), owner.as_ref(), question.as_ref(), keys.as_os_str()])?;
    if is_authorized_file(&kernel) { Err(refused(&tr!("撤销授权", "Revoking"), &error)) } else { Ok(()) }
}

/// Runs a script that asks for the password in the system's own dialog, and gives what it says of errors.
fn ask_administrator(script: &str, args: &[&OsStr]) -> anyhow::Result<String> {
    let output = Command::new("/usr/bin/osascript").args(["-e", script]).args(args).output()?;
    Ok(String::from_utf8_lossy(&output.stderr).trim().to_owned())
}

fn refused(what: &str, error: &str) -> anyhow::Error {
    // -128 is the user's Cancel.
    if error.contains("-128") {
        anyhow!(tr!("已取消{what}", "Cancelled: {what}"))
    } else {
        anyhow!(tr!("{what}失败：{error}", "{what} failed: {error}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lets_nobody_of_another_network_in() {
        let mut s = Settings { tailscale_ports: vec![5900], tailscale_exit: true, ..Settings::default() };
        // What was set before the first login is for the network that comes.
        s.leave_tailnet();
        assert!(!s.enter_tailnet(" home") && s.tailscale_ports == [5900] && s.tailscale_exit);
        // Another login to the same network, as when the one before ends.
        s.leave_tailnet();
        assert!(s.tailscale_ports.is_empty() && !s.tailscale_exit);
        assert!(!s.enter_tailnet(" home") && s.tailscale_ports == [5900] && s.tailscale_exit);
        // Another network, with or without logging out first.
        assert!(s.enter_tailnet(" work") && s.tailscale_ports.is_empty() && !s.tailscale_exit);
        s.tailscale_ports = vec![22];
        s.leave_tailnet();
        assert!(s.enter_tailnet(" home") && s.tailscale_ports == [5900]);
        assert!(s.enter_tailnet(" work") && s.tailscale_ports == [22] && !s.enter_tailnet(" work"));
    }

    #[test]
    fn knows_a_network_without_a_name() {
        let mut s = Settings { tailscale_ports: vec![5900], ..Settings::default() };
        assert!(!s.enter_tailnet("https://a.example ") && s.tailscale_ports == [5900]);
        // It has one now, which makes it no other.
        assert!(!s.enter_tailnet("https://a.example home") && s.tailscale_ports == [5900]);
        assert!(s.enter_tailnet("https://b.example ") && s.tailscale_ports.is_empty());
    }

    #[test]
    fn undoes_one_change_alone() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let before = Settings { tailscale_ports: vec![22], ..Settings::default() };
        let after = Settings { tailscale_ports: vec![], ..before.clone() };
        change(dir, |s| *s = Settings { tailscale_known: Some(vec!["100.64.0.3".into()]), ..after.clone() }).unwrap();
        change_back(dir, &before, &after).unwrap();
        let now = load(dir).unwrap();
        assert_eq!((now.tailscale_ports, now.tailscale_known.unwrap().len()), (vec![22], 1));
    }

    #[test]
    fn a_backup_opens_nothing() {
        // A new setting has to be put in one of the two lists.
        let of_this_mac = [
            "tun",
            "public_dns",
            "system_proxy",
            "agent",
            "agent_usage",
            "share",
            "login",
            "forwards",
            "tailscale",
            "tailscale_server",
            "tailscale_routes",
            "tailscale_ports",
            "tailscale_only",
            "tailscale_ignored",
            "tailscale_networks",
            "tailscale_exit",
            "tailscale_network",
            "tailscale_last",
            "tailscale_others",
            "tailscale_known",
            "tailscale_direct_port",
            "tailscale_awake",
        ];
        let all = serde_json::to_value(Settings::default()).unwrap();
        let mut keys: Vec<&str> = all.as_object().unwrap().keys().map(String::as_str).collect();
        let mut known: Vec<&str> = PREFERENCES.into_iter().chain(of_this_mac).collect();
        keys.sort_unstable();
        known.sort_unstable();
        assert_eq!(keys, known);
        let dir = tempfile::tempdir().unwrap();
        let theirs = serde_json::json!({ "font": "Menlo", "tun": true, "agent": "control", "tailscale_ports": [22] });
        restore(dir.path(), &theirs).unwrap();
        let now = load(dir.path()).unwrap();
        assert_eq!((now.font.as_str(), now.tun, now.agent), ("Menlo", false, Access::Off));
        assert!(now.tailscale_ports.is_empty() && preferences(dir.path()).unwrap().get("tun").is_none());
    }

    #[test]
    fn needs_no_settings_to_give_the_proxy_back() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(FILE), "{ damaged").unwrap();
        assert!(load(dir.path()).is_err());
        sync_proxy(dir.path()).unwrap();
        sync_dns(dir.path()).unwrap();
    }
}
