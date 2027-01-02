//! The settings, and updates of the kernel.

use super::{in_dir, run};
use crate::{kernel, lan, report, rules, settings, updates};
use anyhow::Context as _;
use core_lib::language::Choice;
use core_lib::tailscale::Guest;
use core_lib::tr;
use nsh_core::prelude::*;

/// How the delay of nodes is tested.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct DelayTest {
    /// What is asked for.
    pub url: String,
    /// Seconds between the tests of the automatic groups.
    pub interval: u32,
    /// Milliseconds another node must be faster by before an automatic group changes to it.
    pub tolerance: u32,
}

/// What the settings page changes of the kernel's config.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct KernelOptions {
    /// Resolves what goes out directly: `https://223.5.5.5/dns-query` or an address alone.
    pub direct_dns: String,
    /// Resolves the rest, when the template has such a server.
    pub proxy_dns: Option<String>,
    /// Domains that get real addresses under a TUN.
    pub real_ip: Vec<String>,
    /// Whether the kernel looks into connections for their domain.
    pub sniff: bool,
    /// `system`, `gvisor` or `mixed`; absent when the template has no TUN.
    pub tun_stack: Option<String>,
    /// The TUN's packet size.
    pub tun_mtu: Option<u32>,
    /// Networks the TUN leaves alone.
    pub tun_exclude: Option<Vec<String>>,
}

/// The kernel's version and the latest one.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct UpdateState {
    /// The version in use, or empty without a kernel.
    pub installed: String,
    /// The latest stable release.
    pub latest: String,
    /// Whether the latest is newer.
    pub newer: bool,
}

/// A new version of the app.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct AppRelease {
    /// Its version.
    pub version: String,
    /// The page that has it.
    pub url: String,
}

/// How far the download of the kernel is.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Progress {
    /// The bytes there are.
    pub done: f64,
    /// All of them, or 0 when the server does not say.
    pub total: f64,
}

/// Updates of the kernel, and news of the app.
#[module]
pub struct Updates;

#[module]
impl Updates {
    /// The version in use, or empty before the first one is installed.
    pub async fn installed() -> Result<String, String> {
        in_dir(|dir| core_lib::update::installed(&kernel::binary(dir))).await
    }

    /// Asks GitHub for the latest release.
    pub async fn check() -> Result<UpdateState, String> {
        in_dir(|dir| {
            let installed = core_lib::update::installed(&kernel::binary(dir))?;
            let latest = updates::latest()?.version;
            Ok(UpdateState { newer: core_lib::update::is_newer(&latest, &installed), installed, latest })
        })
        .await
    }

    /// Downloads and installs the latest release, asking for the password when the kernel runs as root.
    pub async fn install() -> Result<(), String> {
        in_dir(updates::install).await
    }

    /// How far that is, while it downloads.
    pub fn progress() -> Option<Progress> {
        updates::progress().map(|(done, total)| Progress { done: done as f64, total: total as f64 })
    }

    /// Before the app is replaced by this version: has the present one come back when that does not open.
    pub async fn guard_app(version: String) -> Result<(), String> {
        in_dir(move |dir| updates::guard_app(dir, &version)).await
    }

    /// The app is open, or was not replaced after all. Gives the version that did not open, once.
    pub async fn app_opened() -> Result<Option<String>, String> {
        in_dir(|dir| {
            core_lib::guard::forget(dir);
            Ok(core_lib::guard::take_failed(dir))
        })
        .await
    }

    /// The latest version of the app, when it is newer than `installed`.
    pub async fn app(installed: String) -> Result<Option<AppRelease>, String> {
        let release = in_dir(move |_| updates::latest_app(&installed)).await?;
        Ok(release.map(|r| AppRelease { version: r.version, url: r.url }))
    }
}

/// A device that may connect to a port.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct PortDevice {
    /// Its name, as it was when it was let in.
    pub title: String,
    /// One of its addresses in the network.
    pub address: String,
}

/// A port of this Mac that only some devices may connect to.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct PortDevices {
    /// The port.
    pub port: u32,
    /// Those that may; none at all when it is empty.
    pub devices: Vec<PortDevice>,
}

fn port_devices((port, guests): (u16, Vec<Guest>)) -> PortDevices {
    let address = |g: &Guest| g.addresses.first().map(ToString::to_string).unwrap_or_default();
    let devices = guests.into_iter().map(|g| PortDevice { address: address(&g), title: g.name }).collect();
    PortDevices { port: port.into(), devices }
}

/// The app's settings.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct SettingsState {
    /// Whether the kernel takes the whole system's traffic.
    pub tun: bool,
    /// Whether a TUN refuses IPv6, which would go around it.
    pub block_ipv6: bool,
    /// Whether the system asks a public DNS server while the TUN is on.
    pub public_dns: bool,
    /// Whether the kernel starts with the app.
    pub auto_start: bool,
    /// Whether the tray shows the speed.
    pub tray_speed: bool,
    /// Whether the system's proxy is set to the kernel while it runs.
    pub system_proxy: bool,
    /// Hosts that programs reach without the system proxy.
    pub bypass: Vec<String>,
    /// A font family, or empty for the system's.
    pub font: String,
    /// `system`, `light` or `dark`.
    pub appearance: String,
    /// `system`, `en` or `zh`.
    pub language: String,
    /// The port programs connect to, when the config has one.
    pub port: Option<u32>,
    /// Minutes between the downloads of the rule sets; `null` downloads by hand only.
    pub rule_set_minutes: Option<u32>,
    /// Whether an automatic group takes over from a node that does not answer.
    pub auto_switch: bool,
    /// Whether the delay of a node counts the time to connect, and not only that of an answer.
    pub delay_connects: bool,
    /// What other programs may ask of the app: `off`, `read` or `control`.
    pub agent: String,
    /// Whether that includes a summary of what programs connected to.
    pub agent_usage: bool,
    /// What other devices of the network may use: `off`, `proxy` or `gateway`.
    pub share: String,
    /// The name the proxy port asks them for, or empty when it lets all in. The password stays here.
    pub share_user: String,
    /// The addresses of this Mac for them.
    pub addresses: Vec<String>,
    /// Whether the system passes on what they send, which a gateway needs. A restart of the Mac ends it.
    pub forwarding: bool,
    /// Whether this Mac is to stay awake while it is a gateway.
    pub keep_awake: bool,
    /// Whether the kernel may run as root, which a TUN needs.
    pub authorized: bool,
    /// Whether the kernel is in the user's Tailscale network.
    pub tailscale: bool,
    /// Who runs that, or empty for Tailscale itself.
    pub tailscale_server: String,
    /// Whether to use the networks that its devices share.
    pub tailscale_routes: bool,
    /// The ports of this Mac that its devices may connect to.
    pub tailscale_ports: Vec<u32>,
    /// The only devices that may, for some of these.
    pub tailscale_only: Vec<PortDevices>,
    /// The networks around this Mac that its devices may reach through it.
    pub tailscale_networks: Vec<String>,
    /// Whether they may go to the internet through it.
    pub tailscale_exit: bool,
    /// The port for direct connections, or `null` for any that is free.
    pub tailscale_direct_port: Option<u32>,
    /// The group or the node by which this Mac connects to the relays, or empty for the direct way.
    pub tailscale_relay: String,
    /// Whether this Mac stays awake while a port is open to them and it has power.
    pub tailscale_awake: bool,
}

/// The app's settings. The kernel follows them when it starts.
#[module]
pub struct Settings;

#[module]
impl Settings {
    /// What they are now.
    pub async fn get() -> Result<SettingsState, String> {
        in_dir(|dir| {
            let settings = settings::load(dir)?;
            Ok(SettingsState {
                tun: settings.tun,
                block_ipv6: settings.block_ipv6,
                public_dns: settings.public_dns,
                auto_start: settings.auto_start,
                tray_speed: settings.tray_speed,
                system_proxy: settings.system_proxy,
                bypass: settings.bypass,
                font: settings.font,
                appearance: settings.appearance,
                language: settings.language.as_str().into(),
                port: kernel::port(dir).ok().map(u32::from),
                rule_set_minutes: settings.rule_set_minutes.map(|m| m as u32),
                auto_switch: settings.auto_switch,
                delay_connects: settings.delay_connects,
                agent: serde_json::to_value(settings.agent)?.as_str().unwrap_or_default().to_owned(),
                agent_usage: settings.agent_usage,
                share: serde_json::to_value(settings.share)?.as_str().unwrap_or_default().to_owned(),
                share_user: settings.login.map(|l| l.user).unwrap_or_default(),
                addresses: core_lib::lan::addresses().iter().map(ToString::to_string).collect(),
                forwarding: core_lib::lan::is_forwarding(),
                keep_awake: settings.keep_awake,
                authorized: settings::is_authorized(dir),
                tailscale: settings.tailscale,
                tailscale_server: settings.tailscale_server,
                tailscale_routes: settings.tailscale_routes,
                tailscale_awake: settings.tailscale_awake,
                tailscale_relay: kernel::load_template(dir).map(|t| core_lib::tailscale::relay(&t)).unwrap_or_default(),
                tailscale_direct_port: settings.tailscale_direct_port.map(u32::from),
                tailscale_only: settings.tailscale_only.into_iter().map(port_devices).collect(),
                tailscale_networks: settings.tailscale_networks,
                tailscale_exit: settings.tailscale_exit,
                tailscale_ports: settings.tailscale_ports.into_iter().map(u32::from).collect(),
            })
        })
        .await
    }

    /// Turns the TUN on or off.
    pub async fn set_tun(on: bool) -> Result<(), String> {
        in_dir(move |dir| settings::change(dir, |s| s.tun = on)).await
    }

    /// Has the TUN refuse IPv6, or leave it alone.
    pub async fn set_block_ipv6(on: bool) -> Result<(), String> {
        in_dir(move |dir| settings::put_to_use(dir, |s| s.block_ipv6 = on)).await
    }

    /// Has the system ask a public DNS server while the TUN is on, or not. `sync_dns` puts it to use.
    pub async fn set_public_dns(on: bool) -> Result<(), String> {
        in_dir(move |dir| settings::put_to_use(dir, |s| s.public_dns = on)).await
    }

    /// Makes the system's DNS servers follow the setting and whether the TUN is on.
    pub async fn sync_dns() -> Result<(), String> {
        in_dir(settings::sync_dns).await
    }

    /// Whether the system asks the router for names, though the TUN is on: those go around it.
    pub async fn asks_router() -> Result<bool, String> {
        in_dir(settings::asks_router).await
    }

    /// Starts the kernel with the app, or not.
    pub async fn set_auto_start(on: bool) -> Result<(), String> {
        in_dir(move |dir| settings::change(dir, |s| s.auto_start = on)).await
    }

    /// Shows the speed in the tray, or not.
    pub async fn set_tray_speed(on: bool) -> Result<(), String> {
        in_dir(move |dir| settings::change(dir, |s| s.tray_speed = on)).await
    }

    /// Counts the time to connect in the delay of a node, or not. The delays there are go.
    pub async fn set_delay_connects(on: bool) -> Result<(), String> {
        in_dir(move |dir| settings::change(dir, |s| s.delay_connects = on)).await
    }

    /// Sets the system's proxy while the kernel runs, or not. `sync_proxy` puts it to use.
    pub async fn set_system_proxy(on: bool) -> Result<(), String> {
        in_dir(move |dir| settings::change(dir, |s| s.system_proxy = on)).await
    }

    /// Sets the hosts that go around the system proxy. `sync_proxy` puts them to use.
    pub async fn set_bypass(hosts: Vec<String>) -> Result<(), String> {
        in_dir(move |dir| settings::change(dir, |s| s.bypass = hosts)).await
    }

    /// Makes the system's proxy follow the setting and whether the kernel runs.
    pub async fn sync_proxy() -> Result<(), String> {
        in_dir(settings::sync_proxy).await
    }

    /// Whether something else changed the system's proxy since.
    pub async fn proxy_taken() -> Result<bool, String> {
        in_dir(settings::is_proxy_taken).await
    }

    /// Sets the font family; empty for the system's.
    pub async fn set_font(family: String) -> Result<(), String> {
        in_dir(move |dir| settings::change(dir, |s| s.font = family)).await
    }

    /// Shows the app light or dark, or as the system is.
    pub async fn set_appearance(appearance: String) -> Result<(), String> {
        in_dir(move |dir| settings::change(dir, |s| s.appearance = appearance)).await
    }

    /// The language of what the app and its log say.
    pub async fn set_language(language: String) -> Result<(), String> {
        in_dir(move |dir| {
            let choice = Choice::of(&language).context(tr!("没有这个选项", "No such option"))?;
            settings::change(dir, |s| s.language = choice)
        })
        .await
    }

    /// Sets the port programs connect to. `sync_proxy` lets the system's proxy follow.
    pub async fn set_port(port: u32) -> Result<(), String> {
        in_dir(move |dir| {
            let port = u16::try_from(port)
                .ok()
                .context(tr!("端口应在 1024 到 65535 之间", "The port must be between 1024 and 65535"))?;
            kernel::check_port(dir, port)?;
            rules::change(dir, |t| core_lib::options::set_port(t, port))
        })
        .await
    }

    /// Sets the minutes between the downloads of the rule sets; `null` for by hand only.
    pub async fn set_rule_set_minutes(minutes: Option<u32>) -> Result<(), String> {
        in_dir(move |dir| settings::change(dir, |s| s.rule_set_minutes = minutes.map(u64::from))).await
    }

    /// Lets an automatic group take over from a node that does not answer, or not.
    pub async fn set_auto_switch(on: bool) -> Result<(), String> {
        in_dir(move |dir| settings::change(dir, |s| s.auto_switch = on)).await
    }

    /// Lets other programs ask the app: `off`, `read`, or `control` to change nodes, mode and rules.
    pub async fn set_agent(access: String) -> Result<(), String> {
        in_dir(move |dir| {
            let access = serde_json::from_value(access.into()).context(tr!("没有这个选项", "No such option"))?;
            settings::change(dir, |s| s.agent = access)
        })
        .await
    }

    /// Lets them read a summary of what programs connected to, or not.
    pub async fn set_agent_usage(on: bool) -> Result<(), String> {
        in_dir(move |dir| settings::change(dir, |s| s.agent_usage = on)).await
    }

    /// How the delay of nodes is tested.
    pub async fn delay_test() -> Result<DelayTest, String> {
        let test = in_dir(|dir| Ok(core_lib::options::read_test(&kernel::load_template(dir)?))).await?;
        Ok(DelayTest { url: test.url, interval: test.interval as u32, tolerance: test.tolerance as u32 })
    }

    /// Changes how the delay of nodes is tested.
    pub async fn set_delay_test(test: DelayTest) -> Result<(), String> {
        let test =
            core_lib::options::Test { url: test.url, interval: test.interval.into(), tolerance: test.tolerance.into() };
        in_dir(move |dir| rules::change(dir, |t| core_lib::options::write_test(t, &test))).await
    }

    /// The font families of this Mac, sorted.
    pub async fn fonts() -> Result<Vec<String>, String> {
        run(|| {
            let names = core_text::font_manager::copy_available_font_family_names();
            // Names with a dot in front are the system's own.
            let mut names: Vec<String> = names.iter().map(|n| n.to_string()).filter(|n| !n.starts_with('.')).collect();
            names.sort_by_key(|n| n.to_lowercase());
            names
        })
        .await
    }

    /// What can be changed of the kernel's config.
    pub async fn options() -> Result<KernelOptions, String> {
        let o = in_dir(|dir| core_lib::options::read(&kernel::load_template(dir)?)).await?;
        let tun = o.tun.as_ref();
        Ok(KernelOptions {
            direct_dns: o.direct_dns,
            proxy_dns: o.proxy_dns,
            real_ip: o.real_ip,
            sniff: o.sniff,
            tun_stack: tun.map(|t| t.stack.clone()),
            tun_mtu: tun.map(|t| t.mtu),
            tun_exclude: tun.map(|t| t.exclude.clone()),
        })
    }

    /// Changes them. A config the kernel refuses is undone.
    pub async fn set_options(options: KernelOptions) -> Result<(), String> {
        let o = options;
        let tun = o.tun_stack.map(|stack| core_lib::options::Tun {
            stack,
            mtu: o.tun_mtu.unwrap_or(1500),
            exclude: o.tun_exclude.unwrap_or_default(),
        });
        let wanted = core_lib::options::Options {
            direct_dns: o.direct_dns,
            proxy_dns: o.proxy_dns,
            real_ip: o.real_ip,
            sniff: o.sniff,
            tun,
        };
        in_dir(move |dir| rules::change(dir, |t| core_lib::options::write(t, &wanted))).await
    }

    /// The names the user has an answer for, as they were written.
    pub async fn names() -> Result<String, String> {
        in_dir(|dir| Ok(core_lib::names::read(&kernel::load_template(dir)?))).await
    }

    /// Changes them, which ends all connections.
    pub async fn set_names(text: String) -> Result<(), String> {
        in_dir(move |dir| rules::change(dir, |t| core_lib::names::write(t, &text))).await
    }

    /// The state of the app for a report of a problem, without what is private.
    pub async fn report() -> Result<String, String> {
        in_dir(report::write).await
    }

    /// Lets other devices use the kernel: `off`, `proxy` or `gateway`. The last asks for an administrator's
    /// password, and so does leaving it.
    pub async fn set_share(share: String) -> Result<(), String> {
        in_dir(move |dir| lan::set(dir, serde_json::from_value(share.into())?)).await
    }

    /// Has the proxy port ask other devices for a name and a password; an empty name lets all in. An
    /// empty password keeps the one there is.
    pub async fn set_share_login(user: String, password: String) -> Result<(), String> {
        in_dir(move |dir| lan::set_login(dir, user.trim(), &password)).await
    }

    /// Asks for an administrator's password, in the system's own dialog, to let the kernel run as root.
    pub async fn authorize() -> Result<(), String> {
        in_dir(settings::authorize).await
    }

    /// Takes that back, with the same question. The kernel that runs is to be started again.
    pub async fn revoke() -> Result<(), String> {
        in_dir(settings::revoke).await
    }
}
