//! Reaches the devices of the user's Tailscale network. The kernel is one of its devices by itself, so no other
//! program is needed, and they reach nothing of this Mac but the ports the user opens to them.

use crate::api::Api;
use crate::config;
use crate::options;
use crate::ports;
use crate::rule_sets;
use crate::tr;
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::fs;
use std::net::IpAddr;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::process::Command;

const KEY: &str = "tailscale";
/// What the kernel knows the network by, and the window calls Tailscale.
pub const TAG: &str = "TAILSCALE";
const DNS: &str = "tailscale-dns";
/// The set of the ports that are open to its devices. No set of the user can have a space in its name.
const PORTS: &str = "TAILSCALE ports";
/// Where the addresses of its devices are, as the starts of all networks within.
const RANGES: [(&str, u8); 2] = [("100.64.0.0", 10), ("fd7a:115c:a1e0::", 48)];
/// Holds the keys of this Mac there. They are root's when the kernel runs as root.
pub const FOLDER: &str = "tailscale";

/// The network a config is to have.
#[derive(Debug, Clone, Copy)]
pub struct Tailnet<'a> {
    /// Who runs it: empty for Tailscale itself.
    pub server: &'a str,
    /// Whether to use the networks that its devices share.
    pub routes: bool,
    /// The ports of this Mac that its devices may connect to.
    pub ports: &'a [u16],
    /// Where the kernel tells of it.
    pub port: u16,
}

/// Notes in a template what [`open`] is to do. The open ports are a rule set, which comes to a file like those of
/// the user: the kernel reads it again when it changes, and no connection ends over a port more or less.
pub(crate) fn join(template: &mut Value, tailnet: &Tailnet, api: &Api) {
    template[KEY] = json!({
        "server": tailnet.server, "routes": tailnet.routes, "port": tailnet.port, "secret": api.secret,
    });
    let own = own_ports(template);
    let ports: Vec<u16> = tailnet.ports.iter().copied().filter(|port| !own.contains(port)).collect();
    let rules = if ports.is_empty() { json!([]) } else { json!([{ "port": ports }]) };
    push(template, &["route", "rule_set"], json!({ "type": "inline", "tag": PORTS, "rules": rules }));
}

/// Puts the network and its names into a config. Whether there is one.
pub(crate) fn open(config: &mut Value) -> bool {
    let Some(wanted) = config.as_object_mut().and_then(|c| c.shift_remove(KEY)) else { return false };
    let server = wanted["server"].as_str().unwrap_or_default();
    // Another server knows nothing of the keys for this one, and this one is there again later.
    let folder = format!("{FOLDER}/{}", if server.is_empty() { KEY.into() } else { rule_sets::id(server) });
    push(
        config,
        &["endpoints"],
        json!({
            "type": "tailscale", "tag": TAG, "state_directory": folder, "taildrop_directory": format!("{FOLDER}/files"),
            "control_url": server, "accept_routes": wanted["routes"],
        }),
    );
    push(
        config,
        &["services"],
        json!({
            "type": "api", "listen": config::LOCAL, "listen_port": wanted["port"], "secret": wanted["secret"],
        }),
    );
    push(
        config,
        &["dns", "servers"],
        json!({
            "type": "tailscale", "tag": DNS, "endpoint": TAG, "accept_search_domain": true,
        }),
    );
    // Who used the program of Tailscale before has the TUN leave its addresses alone, and nothing would get here.
    for tun in config["inbounds"].as_array_mut().into_iter().flatten().filter(|i| i["type"] == "tun") {
        if let Some(excluded) = tun["route_exclude_address"].as_array_mut() {
            excluded.retain(|network| !network.as_str().is_some_and(is_of_tailnet));
        }
    }
    let rules = config["dns"]["rules"].as_array().cloned().unwrap_or_default();
    // Its devices could ask this Mac for names, too.
    let own = [json!({ "inbound": [TAG], "action": "reject" }), json!({ "preferred_by": [DNS], "server": DNS })];
    config["dns"]["rules"] = own.into_iter().chain(rules).collect();
    true
}

/// Sends there what is for its devices, before the usual rules send that out directly, and lets them in at the
/// ports that are open.
pub(crate) fn lead(config: &mut Value) {
    let outbounds = config["outbounds"].as_array().into_iter().flatten();
    let direct = outbounds.filter(|o| o["type"] == "direct").map(|o| o["tag"].clone()).next();
    let open = direct.map(|tag| {
        // What they send to this Mac comes with its loopback address. One rule with all of it would take what meets
        // the address or the set.
        let conditions = [
            json!({ "inbound": [TAG] }),
            json!({ "ip_cidr": ["127.0.0.1/32", "::1/128"] }),
            json!({ "rule_set": [PORTS] }),
        ];
        json!({ "type": "logical", "mode": "and", "rules": conditions, "action": "route", "outbound": tag })
    });
    let rules = [
        // The kernel would connect them to programs that listen to this Mac only, and to its own proxy.
        json!({ "inbound": [TAG], "action": "reject" }),
        json!({ "preferred_by": [TAG], "action": "route", "outbound": TAG }),
        // It takes some seconds to connect. The usual rules would send this to the router meanwhile, and what goes on
        // over UDP would stay there.
        json!({ "ip_cidr": ranges(), "action": "reject" }),
    ];
    config::put_first(config, open.into_iter().chain(rules).collect());
}

/// The ports of the app itself: a proxy without a password for whoever gets there.
fn own_ports(template: &Value) -> Vec<u16> {
    ports::list(template).into_iter().map(|p| p.port).chain(options::port(template)).collect()
}

/// Reads ports like `5900, 21118`, for the user to open to the network.
pub fn read_ports(template: &Value, text: &str) -> Result<Vec<u16>> {
    let own = own_ports(template);
    let mut ports = vec![];
    for word in text.split(|c: char| c.is_whitespace() || [',', '，', '、'].contains(&c)).filter(|w| !w.is_empty()) {
        let Some(port) = word.parse::<u16>().ok().filter(|port| *port > 0) else {
            bail!(tr!("端口应在 1 到 65535 之间：{word}", "A port must be between 1 and 65535: {word}"));
        };
        if own.contains(&port) {
            bail!(tr!("不能开放云帆自己的端口：{port}", "The ports of Yunfan itself cannot be opened: {port}"));
        }
        ports.push(port);
    }
    ports.sort_unstable();
    ports.dedup();
    Ok(ports)
}

/// Leaves the network to this Mac: whoever may use its proxy is not in it by that.
pub(crate) fn keep_out(config: &mut Value, guests: &Value) {
    let mut conditions = guests.as_array().cloned().unwrap_or_default();
    conditions.push(json!({ "preferred_by": [TAG] }));
    let rule = json!({ "type": "logical", "mode": "and", "rules": conditions, "action": "reject" });
    config::put_first(config, vec![rule]);
}

/// Whether a rule is one of those above.
pub(crate) fn is_way(rule: &Value) -> bool {
    is_from(rule) || rule["preferred_by"][0] == TAG || rule["ip_cidr"] == ranges()
}

/// Whether a rule is for what its devices send to this Mac.
fn is_from(rule: &Value) -> bool {
    rule["inbound"][0] == TAG || rule["rules"][0]["inbound"][0] == TAG
}

/// Whether a rule refuses what its devices send to this Mac.
pub fn refuses(rule: &Value) -> bool {
    is_from(rule) && rule["action"] == "reject"
}

/// Whether a connection with this rule, in the words of the kernel, was let in from there.
pub fn is_let_in(rule: &str) -> bool {
    rule.contains(&format!("inbound={TAG}")) && !rule.contains("=> reject")
}

fn ranges() -> Value {
    RANGES.iter().map(|(range, bits)| format!("{range}/{bits}")).collect()
}

/// What a rule of those above takes, in words.
pub(crate) fn describe(rule: &Value) -> Option<String> {
    is_way(rule).then(|| {
        if is_from(rule) {
            tr!("来自 Tailscale 的连接", "Connections from Tailscale")
        } else {
            tr!("Tailscale 网络", "Tailscale network")
        }
    })
}

/// Whether a network like `100.64.0.0/10` has only addresses of its devices.
fn is_of_tailnet(network: &str) -> bool {
    let (address, length) = network.split_once('/').unwrap_or((network, "128"));
    let (Ok(address), Ok(length)) = (address.parse::<IpAddr>(), length.parse::<u8>()) else { return false };
    RANGES.iter().any(|(range, bits)| match (address, range.parse()) {
        (IpAddr::V4(a), Ok(IpAddr::V4(of))) => length >= *bits && (a.to_bits() ^ of.to_bits()) >> (32 - bits) == 0,
        (IpAddr::V6(a), Ok(IpAddr::V6(of))) => length >= *bits && (a.to_bits() ^ of.to_bits()) >> (128 - bits) == 0,
        _ => false,
    })
}

fn push(config: &mut Value, path: &[&str], item: Value) {
    let list = path.iter().fold(config, |at, key| &mut at[*key]);
    match list.as_array_mut() {
        Some(all) => all.push(item),
        None => *list = json!([item]),
    }
}

/// Where the kernel with this config tells of the network, when it has one.
pub fn port(config: &Value) -> Option<u16> {
    let service = config["services"].as_array()?.iter().find(|s| s["type"] == "api")?;
    service["listen_port"].as_u64()?.try_into().ok()
}

/// The address of a server as the kernel needs it; empty for Tailscale itself.
pub fn server(text: &str) -> Result<String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(String::new());
    }
    let wrong = || tr!("请填写 https:// 开头的网址", "Enter an address that begins with https://");
    let url = url::Url::parse(text).ok().filter(|u| u.has_host()).with_context(wrong)?;
    // The kernel talks to it in a way of its own that nobody can read, so http will do.
    if !["https", "http"].contains(&url.scheme()) {
        bail!(wrong());
    }
    Ok(url.as_str().trim_end_matches('/').to_owned())
}

/// Whether a kernel that runs as the user can open this and all in it: it would not start otherwise.
pub fn is_own(path: &Path) -> bool {
    let Ok(about) = fs::symlink_metadata(path) else { return true };
    // SAFETY: it only gives a number.
    let is_own = about.uid() == unsafe { libc::getuid() };
    let has_own = || fs::read_dir(path).is_ok_and(|all| all.flatten().all(|entry| self::is_own(&entry.path())));
    is_own && (!about.is_dir() || has_own())
}

/// How this Mac stands with the network.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct State {
    /// `Running`, `NeedsLogin` and others, as Tailscale has it.
    pub state: String,
    /// The page to log in at, when it waits for that.
    pub login: String,
    /// The name of the network.
    pub network: String,
}

/// Asks the kernel, which listens at `api` for this.
pub fn state(binary: &Path, api: &Api) -> Result<State> {
    Ok(read(&ask(binary, api, &["status"])?))
}

/// Takes this Mac out of the network. The kernel then waits for another login.
pub fn log_out(binary: &Path, api: &Api) -> Result<()> {
    ask(binary, api, &["logout"]).map(drop)
}

/// The addresses of its devices with their names, without that of the network.
pub fn devices(binary: &Path, api: &Api) -> Result<Vec<(String, String)>> {
    let said = ask(binary, api, &["peer", "list"])?;
    let device = |line: &str| {
        let (name, rest) = line.split_once('\t')?;
        Some((rest.split('\t').next()?.to_owned(), name.split('.').next()?.to_owned()))
    };
    Ok(said.lines().filter_map(device).collect())
}

/// The kernel has a client for what it serves there.
fn ask(binary: &Path, api: &Api, what: &[&str]) -> Result<String> {
    let mut command = Command::new(binary);
    command.args(["api", "tailscale"]).args(what);
    // Everybody can read the arguments of a program.
    command.env("BOX_API_URL", format!("http://{}:{}", config::LOCAL, api.port)).env("BOX_API_SECRET", &api.secret);
    let output = command.output().context(tr!("无法运行 sing-box", "Could not run sing-box"))?;
    if !output.status.success() {
        bail!(crate::kernel::fatal(&output.stderr));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Reads lines like `  Network:  example.ts.net`.
fn read(text: &str) -> State {
    let field = |name: &str| {
        let values = text.lines().filter_map(|l| l.trim().strip_prefix(name)?.strip_prefix(':'));
        values.map(|v| v.trim().to_owned()).next().unwrap_or_default()
    };
    // A server could send anything for the system to open.
    let login = Some(field("Log in")).filter(|url| url.starts_with("https://") || url.starts_with("http://"));
    State { state: field("State"), login: login.unwrap_or_default(), network: field("Network") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_the_kernel_says() {
        let text = "TAILSCALE\n  State:    NeedsLogin\n  Log in:   https://login.example/a/1\n";
        let state = read(text);
        assert_eq!((state.state.as_str(), state.login.as_str()), ("NeedsLogin", "https://login.example/a/1"));
        let state = read("TAILSCALE\n  State:    Running\n  Network:  me@mail.example\n");
        assert_eq!((state.state.as_str(), state.network.as_str()), ("Running", "me@mail.example"));
        assert_eq!(read("x\n  Log in:  file:///etc/passwd").login, "");
    }

    #[test]
    fn has_the_tun_take_its_addresses() {
        let of = ["100.64.0.0/10", "100.100.100.100/32", "100.127.255.1", "fd7a:115c:a1e0::/48", "fd7a:115c:a1e0:1::1"];
        assert!(of.into_iter().all(is_of_tailnet));
        let others = ["100.0.0.0/8", "100.128.0.0/10", "10.0.0.0/8", "fd00::/8", "fd7a:115c:a1e1::/48", "x"];
        assert!(!others.into_iter().any(is_of_tailnet));
        let tun = json!({ "type": "tun", "route_exclude_address": ["100.64.0.0/10", "10.0.0.0/8"] });
        let mut config = json!({ "inbounds": [tun], "dns": {}, (KEY): { "server": "", "port": 1 } });
        assert!(open(&mut config));
        assert_eq!(config["inbounds"][0]["route_exclude_address"], json!(["10.0.0.0/8"]));
    }

    #[test]
    fn opens_no_port_of_the_app() {
        let template = json!({ "inbounds": [{ "type": "mixed", "listen_port": 7890 }], "ports": [{ "port": 7901, "outbound": "DIRECT" }] });
        assert_eq!(read_ports(&template, " 21118，5900, 5900").unwrap(), [5900, 21118]);
        assert!(read_ports(&template, "").unwrap().is_empty());
        assert!(["0", "70000", "ssh", "5900, 7890", "7901"].iter().all(|text| read_ports(&template, text).is_err()));
    }

    #[test]
    fn takes_the_address_of_a_server() {
        assert_eq!(server(" ").unwrap(), "");
        assert_eq!(server(" https://hs.example/ ").unwrap(), "https://hs.example");
        assert_eq!(server("http://192.0.2.1:8080").unwrap(), "http://192.0.2.1:8080");
        assert!(["hs.example", "ftp://hs.example", "https://"].iter().all(|text| server(text).is_err()));
    }

    #[test]
    fn knows_whose_the_keys_are() {
        let dir = tempfile::tempdir().unwrap();
        assert!(is_own(&dir.path().join("none")));
        fs::create_dir_all(dir.path().join("a/b")).unwrap();
        fs::write(dir.path().join("a/b/key"), "").unwrap();
        assert!(is_own(dir.path()));
        // Of root, as all of the system.
        assert!(!is_own(Path::new("/usr/bin")));
        std::os::unix::fs::symlink("/usr/bin", dir.path().join("a/link")).unwrap();
        assert!(is_own(dir.path()), "a link is the user's own");
    }
}
