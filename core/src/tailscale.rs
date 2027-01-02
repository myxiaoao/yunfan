//! Reaches the devices of the user's Tailscale network. The kernel is one of its devices by itself, so no other
//! program is needed, and they reach nothing of this Mac but the ports the user opens to them.

use crate::api::Api;
use crate::config;
use crate::groups;
use crate::lan;
use crate::options;
use crate::ports;
use crate::rule_sets;
use crate::rules;
use crate::tr;
use crate::update;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const KEY: &str = "tailscale";
/// What the kernel knows the network by, and the window calls Tailscale.
pub const TAG: &str = "TAILSCALE";
const DNS: &str = "tailscale-dns";
/// Where the template has the way to the relays. It is there and not in the settings, as it is the name of a group or
/// a node, which can get another.
const RELAY: &str = "tailscale_relay";
/// The set of the ports that are open to its devices. No set of the user can have a space in its name.
const PORTS: &str = "TAILSCALE ports";
/// The set of the addresses this Mac has itself, which change with the network it is in.
const OWN: &str = "TAILSCALE own";
/// Where the addresses of its devices are, as the starts of all networks within.
const RANGES: [(&str, u8); 2] = [("100.64.0.0", 10), ("fd7a:115c:a1e0::", 48)];
/// Where the networks can be that this Mac shares.
const PRIVATE: [(&str, u8); 4] = [("10.0.0.0", 8), ("172.16.0.0", 12), ("192.168.0.0", 16), ("fc00::", 7)];
/// How long a device is asked for a direct way.
const PING_TIME: Duration = Duration::from_secs(5);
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
    /// The only devices that may, for some of these ports.
    pub only: &'a Only,
    /// The networks around this Mac that its devices may reach through it.
    pub networks: &'a [String],
    /// Whether they may go to the internet through it, by the rules of the user.
    pub is_exit: bool,
    /// The addresses of this Mac, which would lead them past the ports above.
    pub own: &'a [IpAddr],
    /// Where the devices reach this Mac without a relay, for a router that passes it on. `None` for any that is free.
    pub direct_port: Option<u16>,
    /// Where the kernel tells of it.
    pub port: u16,
    /// Whether the kernel takes the way to the relays from its config, as [`takes_relay_way`] says.
    pub takes_relay_way: bool,
}

/// Whether a kernel of this version takes the way to the relays from its config. One before that only hears of it as
/// it starts, and a later one does not listen then any more.
pub fn takes_relay_way(version: &str) -> bool {
    update::is_newer(version, "1.14.999")
}

/// The devices that may connect to a port, by the port. One that is not in it is for all.
pub type Only = BTreeMap<u16, Vec<Guest>>;

/// A device that may connect. Nobody else can have its addresses, as each packet proves whose it is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Guest {
    /// For the user, as it is not always listed.
    pub name: String,
    pub addresses: Vec<IpAddr>,
}

/// Whether a device may connect to a port.
pub fn lets_in(ports: &[u16], only: &Only, port: u16, from: IpAddr) -> bool {
    ports.contains(&port) && only.get(&port).is_none_or(|all| all.iter().any(|g| g.addresses.contains(&from)))
}

/// Notes in a template what [`open`] is to do. The open ports and the addresses of this Mac are rule sets, which come
/// to files like those of the user: the kernel reads them again when they change, and no connection ends over a port
/// more or less.
pub(crate) fn join(template: &mut Value, tailnet: &Tailnet, api: &Api) {
    template[KEY] = json!({
        "server": tailnet.server, "routes": tailnet.routes, "networks": tailnet.networks, "exit": tailnet.is_exit,
        "direct_port": tailnet.direct_port, "port": tailnet.port, "secret": api.secret,
        "takes_relay_way": tailnet.takes_relay_way,
    });
    let closed = own_ports(template);
    let ports = tailnet.ports.iter().filter(|port| !closed.contains(port));
    let (some, all): (Vec<u16>, Vec<u16>) = ports.partition(|port| tailnet.only.contains_key(port));
    let to_some = some.into_iter().filter_map(|port| {
        let from: Vec<IpAddr> = tailnet.only[&port].iter().flat_map(|g| g.addresses.clone()).collect();
        // Without any address the rule would count for all.
        (!from.is_empty()).then(|| json!({ "port": [port], "source_ip_cidr": from }))
    });
    let to_all = (!all.is_empty()).then(|| json!({ "port": all }));
    let rules: Vec<Value> = to_all.into_iter().chain(to_some).collect();
    push(template, &["route", "rule_set"], json!({ "type": "inline", "tag": PORTS, "rules": rules }));
    if tailnet.is_exit || !tailnet.networks.is_empty() {
        let tuns = template["inbounds"].as_array().into_iter().flatten().filter(|i| i["type"] == "tun");
        let tuns = tuns.flat_map(|i| i["address"].as_array().cloned().unwrap_or_default());
        let own = lan::LOOPBACK.iter().map(|n| json!(n)).chain(tailnet.own.iter().map(|a| json!(a))).chain(tuns);
        let rules = json!([{ "ip_cidr": own.collect::<Vec<_>>() }]);
        push(template, &["route", "rule_set"], json!({ "type": "inline", "tag": OWN, "rules": rules }));
    }
}

/// Puts the network and its names into a config. Whether there is one.
pub(crate) fn open(config: &mut Value) -> bool {
    let Some(wanted) = config.as_object_mut().and_then(|c| c.shift_remove(KEY)) else { return false };
    let server = wanted["server"].as_str().unwrap_or_default();
    // Another server knows nothing of the keys for this one, and this one is there again later.
    let folder = format!("{FOLDER}/{}", if server.is_empty() { KEY.into() } else { rule_sets::id(server) });
    let mut endpoint = json!({
        "type": "tailscale", "tag": TAG, "state_directory": folder, "taildrop_directory": format!("{FOLDER}/files"),
        "control_url": server, "accept_routes": wanted["routes"], "advertise_routes": wanted["networks"],
        "advertise_exit_node": wanted["exit"],
    });
    if wanted["direct_port"].is_number() {
        endpoint["listen_port"] = wanted["direct_port"].clone();
    }
    if wanted["relay"]["outbound"].is_string() {
        endpoint["derp_dialer"] = json!({ "detour": wanted["relay"]["outbound"] });
        endpoint["derp_region"] = wanted["relay"]["region"].clone();
    }
    push(config, &["endpoints"], endpoint);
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
    // Its devices could ask this Mac for names, too. Those that go to the internet through it have to.
    let refuse = (wanted["exit"] != true).then(|| json!({ "inbound": [TAG], "action": "reject" }));
    let lead = json!({ "preferred_by": [DNS], "server": DNS });
    config["dns"]["rules"] = refuse.into_iter().chain([lead]).chain(rules).collect();
    true
}

/// Sends there what is for its devices, before the usual rules send that out directly, and lets them in at the
/// ports that are open.
pub(crate) fn lead(config: &mut Value) -> Result<()> {
    let networks = endpoint(config).map(|e| e["advertise_routes"].clone()).filter(|n| n[0].is_string());
    let is_exit = is_exit(config);
    let outbounds = config["outbounds"].as_array().into_iter().flatten();
    let direct = outbounds.filter(|o| o["type"] == "direct").map(|o| o["tag"].clone()).next();
    if is_exit {
        // The rules of the user are next for what goes to the internet, and could lead back here.
        let private = json!({ "ip_is_private": true });
        let mut beyond = vec![private];
        beyond.extend(networks.clone().map(|networks| json!({ "ip_cidr": networks, "invert": true })));
        let mut own = vec![
            json!({ "rule_set": [OWN] }),
            lan::own_names(),
            json!({ "type": "logical", "mode": "and", "rules": beyond }),
        ];
        // A name can have an address in what is shared and one beyond, and one of them is enough for that rule.
        // A condition without any address would take all there is.
        let not_shared = networks.as_ref().map(not_shared).filter(|left| !left.is_empty());
        own.extend(not_shared.map(|left| json!({ "ip_cidr": left })));
        let hidden = json!({ "type": "logical", "mode": "or", "rules": own });
        lan::keep_out(config, &json!([{ "inbound": [TAG] }]), &hidden)?;
    }
    let mut rules: Vec<Value> = vec![];
    // What they send to this Mac comes with its loopback address. One rule with all of it would take what meets the
    // address or the set.
    rules.extend(direct.as_ref().map(|tag| {
        let conditions = [
            json!({ "inbound": [TAG] }),
            json!({ "ip_cidr": ["127.0.0.1/32", "::1/128"] }),
            json!({ "rule_set": [PORTS] }),
        ];
        json!({ "type": "logical", "mode": "and", "rules": conditions, "action": "route", "outbound": tag })
    }));
    if is_exit || networks.is_some() {
        rules.push(json!({ "inbound": [TAG], "rule_set": [OWN], "action": "reject" }));
    }
    rules.extend(
        direct.zip(networks).map(
            |(tag, networks)| json!({ "inbound": [TAG], "ip_cidr": networks, "action": "route", "outbound": tag }),
        ),
    );
    rules.push(if is_exit {
        // They reach each other by themselves, as far as the network lets them.
        json!({ "inbound": [TAG], "preferred_by": [TAG], "action": "reject" })
    } else {
        // The kernel would connect them to programs that listen to this Mac only, and to its own proxy.
        json!({ "inbound": [TAG], "action": "reject" })
    });
    rules.extend(ways());
    config::put_first(config, rules);
    Ok(())
}

fn endpoint(config: &Value) -> Option<&Value> {
    config["endpoints"].as_array().into_iter().flatten().find(|e| e["tag"] == TAG)
}

/// Whether its devices go to the internet through this Mac.
pub(crate) fn is_exit(config: &Value) -> bool {
    endpoint(config).is_some_and(|e| e["advertise_exit_node"] == true)
}

/// The group or the node by which this Mac connects to the relays; empty for the direct way.
pub fn relay(template: &Value) -> String {
    template[RELAY]["outbound"].as_str().unwrap_or_default().to_owned()
}

/// `region` is that of the relays which are the fastest by this way, as [`crate::derp::nearest`] finds it.
pub fn set_relay(template: &mut Value, outbound: &str, region: Option<u32>) -> Result<()> {
    if outbound == rules::REJECT {
        bail!(tr!("中继不能走拦截", "Relays cannot be blocked"));
    }
    let template = template.as_object_mut().context(tr!("模板格式错误", "The template is damaged"))?;
    match outbound.is_empty() {
        true => drop(template.shift_remove(RELAY)),
        false => drop(template.insert(RELAY.into(), json!({ "outbound": outbound, "region": region }))),
    }
    Ok(())
}

/// Takes the way to the relays out of a config that has all its outbounds. One that is gone counts as none: the user
/// may be far away, and could not reach this Mac any more. Gives it for a kernel that hears of it as it starts, and
/// leaves it to [`open`] for one that takes it from its config.
pub(crate) fn take_relay(config: &mut Value) -> Option<String> {
    let way = config.as_object_mut()?.shift_remove(RELAY)?;
    let outbound = way["outbound"].as_str().filter(|to| groups::choices(config).iter().any(|c| c == to))?.to_owned();
    if config[KEY]["takes_relay_way"] != true {
        return Some(outbound);
    }
    // It refuses a way without a region.
    if way["region"].is_number() {
        config[KEY]["relay"] = way;
    }
    None
}

/// The ports of the app itself: a proxy without a password for whoever gets there.
pub fn own_ports(template: &Value) -> Vec<u16> {
    ports::list(template).into_iter().map(|p| p.port).chain(options::port(template)).collect()
}

/// The private networks without those that are shared.
fn not_shared(networks: &Value) -> Vec<String> {
    let read = |text: &str| text.split_once('/').and_then(|(a, n)| Some((a.parse().ok()?, n.parse().ok()?)));
    let shared: Vec<Network> = networks.as_array().into_iter().flatten().filter_map(|n| read(n.as_str()?)).collect();
    let all = PRIVATE.iter().filter_map(|(address, length)| Some((address.parse().ok()?, *length)));
    all.flat_map(|network| without(network, &shared)).collect()
}

type Network = (IpAddr, u8);

/// What is left of a network, in halves of halves.
fn without((address, length): Network, shared: &[Network]) -> Vec<String> {
    let holds = |outer: Network, inner: Network| {
        outer.1 <= inner.1 && lan::first(inner.0, outer.1).is_some_and(|first| first == outer.0)
    };
    if shared.iter().any(|s| holds(*s, (address, length))) {
        return vec![];
    }
    if !shared.iter().any(|s| holds((address, length), *s)) {
        return vec![format!("{address}/{length}")];
    }
    let second = match address {
        IpAddr::V4(a) => IpAddr::from(Ipv4Addr::from_bits(a.to_bits() | 1 << (31 - length))),
        IpAddr::V6(a) => IpAddr::from(Ipv6Addr::from_bits(a.to_bits() | 1 << (127 - length))),
    };
    [address, second].into_iter().flat_map(|half| without((half, length + 1), shared)).collect()
}

/// The networks in a text like `192.168.1.0/24, 10.0.0.0/8`. Only private ones: what is on the internet has its rules.
pub fn read_networks(text: &str) -> Result<Vec<String>> {
    let mut networks = vec![];
    for word in words(text) {
        let Some(network) = network(word) else {
            bail!(tr!(
                "请填写内网网段，例如 192.168.1.0/24：{word}",
                "Enter private networks such as 192.168.1.0/24: {word}"
            ));
        };
        if !networks.contains(&network) {
            networks.push(network);
        }
    }
    Ok(networks)
}

/// A private network with its first address, whichever of its addresses was given.
fn network(text: &str) -> Option<String> {
    let (address, length) = text.split_once('/')?;
    let (address, length) = (address.parse::<IpAddr>().ok()?, length.parse::<u8>().ok()?);
    let is_in = |of: &str, bits: u8| length >= bits && lan::first(address, bits) == of.parse().ok();
    let is_private = PRIVATE.iter().any(|(of, bits)| is_in(of, *bits));
    let first = lan::first(address, length).filter(|_| is_private && !is_of_tailnet(text))?;
    Some(format!("{first}/{length}"))
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| c.is_whitespace() || [',', '，', '、'].contains(&c)).filter(|w| !w.is_empty())
}

/// Reads ports like `5900, 21118`, for the user to open to the network.
pub fn read_ports(template: &Value, text: &str) -> Result<Vec<u16>> {
    let own = own_ports(template);
    let mut ports = vec![];
    for word in words(text) {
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

/// Reads the port for direct connections; `None` for an empty text. Those below are for services of the system.
pub fn read_direct_port(text: &str) -> Result<Option<u16>> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let port = text.parse::<u16>().ok().filter(|port| *port >= 1024);
    port.map(Some).with_context(|| {
        tr!("请填写一个 1024 到 65535 之间的端口：{text}", "Enter one port between 1024 and 65535: {text}")
    })
}

/// Leaves the network to this Mac: whoever may use its proxy is not in it by that.
pub(crate) fn keep_out(config: &mut Value, guests: &Value) {
    config::put_first(config, vec![refusal(guests)]);
}

fn refusal(guests: &Value) -> Value {
    let mut conditions = guests.as_array().cloned().unwrap_or_default();
    conditions.push(json!({ "preferred_by": [TAG] }));
    json!({ "type": "logical", "mode": "and", "rules": conditions, "action": "reject" })
}

/// Sends there, too, what the user has a name for. A program that uses the proxy asks by that name, and where it leads
/// is only known after these `steps`. Whoever is kept out of the network stays out.
pub(crate) fn lead_names(config: &mut Value, steps: &[Value], guests: Option<&Value>) {
    let is_exit = is_exit(config);
    let Some(rules) = config["route"]["rules"].as_array_mut() else { return };
    let Some(at) = rules.iter().rposition(|r| steps.contains(r)) else { return };
    let others = is_exit.then(|| json!([{ "inbound": [TAG] }]));
    let kept_out = guests.into_iter().chain(&others).map(refusal);
    let lead = kept_out.chain(ways()).collect::<Vec<_>>();
    rules.splice(at + 1..at + 1, lead);
}

/// To its devices. It takes some seconds to connect: the usual rules would send this to the router meanwhile, and what
/// goes on over UDP would stay there.
fn ways() -> [Value; 2] {
    [
        json!({ "preferred_by": [TAG], "action": "route", "outbound": TAG }),
        json!({ "ip_cidr": ranges(), "action": "reject" }),
    ]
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

/// Whether a connection with this rule, in the words of the kernel, was let in to an open port.
pub fn is_let_in(rule: &str) -> bool {
    rule.contains(&format!("inbound={TAG}")) && rule.contains(PORTS) && !rule.contains("=> reject")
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

/// Whether an address, or a network like `100.64.0.0/10`, has only addresses of its devices.
pub fn is_of_tailnet(network: &str) -> bool {
    let (address, length) = network.split_once('/').unwrap_or((network, "128"));
    let (Ok(address), Ok(length)) = (address.parse::<IpAddr>(), length.parse::<u8>()) else { return false };
    RANGES.iter().any(|(range, bits)| length >= *bits && lan::first(address, *bits) == range.parse().ok())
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

/// A device as the list of all has it.
#[derive(Debug, Clone, PartialEq)]
pub struct Listed {
    /// With that of the network, as `nas.example.ts.net`.
    pub name: String,
    pub address: String,
    pub is_online: bool,
    /// Whether it is this Mac.
    pub is_own: bool,
}

/// The name of a device without that of its network.
pub fn title(name: &str) -> &str {
    name.split('.').next().unwrap_or(name)
}

/// All devices, this Mac first and then those that are online.
pub fn devices(binary: &Path, api: &Api) -> Result<Vec<Listed>> {
    Ok(read_list(&ask(binary, api, &["peer", "list"])?))
}

fn read_list(text: &str) -> Vec<Listed> {
    let device = |(i, line): (usize, &str)| {
        let mut parts = line.split('\t').map(str::to_owned);
        let (name, address, online) = (parts.next()?, parts.next()?, parts.next()?);
        Some(Listed { name, address, is_online: online == "yes", is_own: i == 0 })
    };
    text.lines().enumerate().filter_map(device).collect()
}

/// All there is to know of a device.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Details {
    /// What it calls itself.
    pub host: String,
    pub user: String,
    pub os: String,
    pub addresses: Vec<String>,
    /// Whether something was sent or received lately.
    pub is_active: bool,
    pub is_expired: bool,
    /// Whether somebody else shares it with the user.
    pub is_shared: bool,
    /// Whether others may go to the internet through it.
    pub is_exit: bool,
    /// Bytes since the kernel started.
    pub received: u64,
    pub sent: u64,
    /// When its login ends and when it was online last, as RFC 3339 has it, or empty.
    pub expires: String,
    pub seen: String,
}

pub fn details(binary: &Path, api: &Api, name: &str) -> Result<Details> {
    Ok(read_details(&ask(binary, api, &["peer", "show", name])?))
}

fn read_details(text: &str) -> Details {
    // A dash stands for nothing.
    let field = |name: &str| Some(field(text, name)).filter(|v| v != "-").unwrap_or_default();
    let is = |name: &str| field(name) == "yes";
    Details {
        host: field("Host name"),
        user: field("User"),
        os: field("OS"),
        addresses: field("IPs").split(", ").filter(|a| !a.is_empty()).map(str::to_owned).collect(),
        is_active: is("Active"),
        is_expired: is("Expired"),
        is_shared: is("Sharee node"),
        is_exit: ["offered", "in use"].contains(&field("Exit node").as_str()),
        received: field("Rx").parse().unwrap_or_default(),
        sent: field("Tx").parse().unwrap_or_default(),
        expires: field("Key expiry"),
        seen: field("Last seen"),
    }
}

/// How this Mac reaches a device.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub is_direct: bool,
    /// The address it answers at, or the name of the relay between.
    pub via: String,
    pub delay: Duration,
}

/// Asks a device for an answer, or gives `None` without one. A first answer can come through a relay while both look
/// for the direct way, so it is asked for a few seconds.
pub fn ping(binary: &Path, api: &Api, name: &str) -> Result<Option<Link>> {
    let mut child = command(binary, api, &["ping", name]).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
    let start = Instant::now();
    while child.try_wait()?.is_none() && start.elapsed() < PING_TIME {
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = child.kill();
    let said = child.wait_with_output()?.stdout;
    Ok(String::from_utf8_lossy(&said).lines().filter_map(read_pong).next_back())
}

/// Reads `pong from nas (100.64.0.2) via 192.0.2.1:41641 in 5ms`, or `via DERP(tok)` through a relay.
fn read_pong(line: &str) -> Option<Link> {
    let (via, time) = line.strip_prefix("pong from ")?.split_once(") via ")?.1.rsplit_once(" in ")?;
    let relay = via.strip_prefix("DERP(").and_then(|v| v.strip_suffix(')')).or(via.strip_prefix("peer relay "));
    let at = time.find(|c: char| !c.is_ascii_digit() && c != '.')?;
    let unit = match &time[at..] {
        "s" => 1.0,
        "ms" => 1e-3,
        // Two signs look alike.
        "µs" | "μs" => 1e-6,
        _ => return None,
    };
    let delay = Duration::try_from_secs_f64(time[..at].parse::<f64>().ok()? * unit).ok()?;
    Some(Link { is_direct: relay.is_none(), via: relay.unwrap_or(via).to_owned(), delay })
}

/// The kernel has a client for what it serves there.
pub(crate) fn command(binary: &Path, api: &Api, what: &[&str]) -> Command {
    let mut command = Command::new(binary);
    command.args(["api", "tailscale"]).args(what);
    // Everybody can read the arguments of a program.
    command.env("BOX_API_URL", format!("http://{}:{}", config::LOCAL, api.port)).env("BOX_API_SECRET", &api.secret);
    command
}

pub(crate) fn ask(binary: &Path, api: &Api, what: &[&str]) -> Result<String> {
    let output = command(binary, api, what).output().context(tr!("无法运行 sing-box", "Could not run sing-box"))?;
    if !output.status.success() {
        bail!(crate::kernel::fatal(&output.stderr));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// What stands behind a name in lines like `  Network:  example.ts.net`.
fn field(text: &str, name: &str) -> String {
    let values = text.lines().filter_map(|l| l.trim().strip_prefix(name)?.strip_prefix(':'));
    values.map(|v| v.trim().to_owned()).next().unwrap_or_default()
}

fn read(text: &str) -> State {
    // A server could send anything for the system to open.
    let login = Some(field(text, "Log in")).filter(|url| url.starts_with("https://") || url.starts_with("http://"));
    State { state: field(text, "State"), login: login.unwrap_or_default(), network: field(text, "Network") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_what_is_private_and_not_shared() {
        let rest = not_shared(&json!(["10.128.0.0/9", "192.168.0.0/16", "fd00::/8"]));
        assert_eq!(rest, ["10.0.0.0/9", "172.16.0.0/12", "fc00::/8"]);
        // All but the one network, in as many parts as there are bits between.
        let rest = not_shared(&json!(["192.168.1.0/24"]));
        assert_eq!(rest.iter().filter(|n| n.starts_with("192.168.")).count(), 8);
        assert!(rest.contains(&"192.168.0.0/24".to_owned()) && !rest.contains(&"192.168.1.0/24".to_owned()));
    }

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
    fn reads_a_port_for_direct_connections() {
        assert_eq!(read_direct_port(" 41641 ").unwrap(), Some(41641));
        assert_eq!(read_direct_port(" ").unwrap(), None);
        assert!(["0", "443", "65536", "41641, 41642", "x"].iter().all(|text| read_direct_port(text).is_err()));
    }

    #[test]
    fn shares_only_private_networks() {
        let read = |text: &str| read_networks(text).unwrap();
        assert_eq!(read(" 192.168.1.7/24，10.0.0.0/8 192.168.1.0/24"), ["192.168.1.0/24", "10.0.0.0/8"]);
        assert_eq!(read("172.16.5.4/32, fd00:1::1/64"), ["172.16.5.4/32", "fd00:1::/64"]);
        assert!(read("").is_empty());
        let not = [
            "192.168.1.1",
            "nas",
            "0.0.0.0/0",
            "::/0",
            "192.168.0.0/8",
            "203.0.113.0/24",
            "127.0.0.0/8",
            "10.0.0.0/33",
            "100.64.0.0/10",
            "fd7a:115c:a1e0::/64",
        ];
        assert!(not.iter().all(|text| read_networks(text).is_err()));
    }

    #[test]
    fn reads_the_devices() {
        let list = read_list("mac.example.ts.net\t100.64.0.1\tyes\nnas.example.ts.net\t100.64.0.2\tno\n");
        assert_eq!(
            list.iter().map(|d| (title(&d.name), d.is_own, d.is_online)).collect::<Vec<_>>(),
            [("mac", true, true), ("nas", false, false)]
        );
        let text = "DNS name:       nas.example.ts.net\nHost name:      NAS\nUser:           me@mail.example (Me)\n\
            OS:             linux\nIPs:            100.64.0.2, fd7a:115c:a1e0::2\nOnline:         no\nActive:         yes\n\
            Expired:        no\nSharee node:    no\nExit node:      offered\nRx:             8532\nTx:             4132\n\
            Key expiry:     2027-06-28T22:00:52+08:00\nLast seen:      -\nSSH host keys:  -\n";
        let nas = read_details(text);
        assert_eq!((nas.host.as_str(), nas.os.as_str(), nas.received, nas.sent), ("NAS", "linux", 8532, 4132));
        assert_eq!((nas.addresses.len(), nas.is_active, nas.is_expired, nas.is_exit), (2, true, false, true));
        assert_eq!((nas.expires.as_str(), nas.seen.as_str()), ("2027-06-28T22:00:52+08:00", ""));
    }

    #[test]
    fn tells_a_direct_way_from_a_relay() {
        let pong = |via: &str| read_pong(&format!("pong from nas (100.64.0.2) via {via}")).unwrap();
        let direct = pong("192.0.2.1:41641 in 59ms");
        assert_eq!((direct.is_direct, direct.via.as_str(), direct.delay.as_millis()), (true, "192.0.2.1:41641", 59));
        let relayed = pong("DERP(tok) in 1.204s");
        assert_eq!((relayed.is_direct, relayed.via.as_str(), relayed.delay.as_millis()), (false, "tok", 1204));
        assert_eq!(pong("[2001:db8::1]:41641 in 397µs").delay.as_micros(), 397);
        assert!(!pong("peer relay 192.0.2.9:1 in 5ms").is_direct);
        assert_eq!(read_pong("direct connection not established"), None);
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
