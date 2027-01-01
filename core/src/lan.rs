//! Lets other devices of the local network use the kernel: its proxy port, or all of it as their gateway.

use crate::config;
use crate::options;
use crate::rules;
use crate::tr;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::ffi::CStr;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

const KEY: &str = "lan";
/// What the tags of its inbounds begin with.
pub(crate) const MARK: &str = "lan-";
/// This Mac itself, which a system also reaches when it is asked for no address.
pub(crate) const LOOPBACK: [&str; 4] = ["127.0.0.0/8", "0.0.0.0/8", "::1/128", "::/128"];
/// IPv4 addresses as IPv6 writes them, `::ffff:127.0.0.1`. The kernel compares them as they are, and connects to them
/// as the others.
const MAPPED: &str = "::ffff:0:0/96";
/// Where a device can be: private networks, and the address this Mac has on its own TUN.
const PRIVATE: [&str; 5] = ["10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16", "169.254.0.0/16", "198.18.0.0/15"];

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Share {
    #[default]
    Off,
    /// The proxy port, for devices that are told of it.
    Proxy,
    /// That, and all traffic of devices whose gateway and DNS server is this Mac.
    Gateway,
}

/// Who may use a proxy port.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Login {
    pub user: String,
    pub password: String,
}

impl Login {
    /// The one to keep: an empty `user` lets all in, and an empty `password` leaves the one of `before`.
    pub fn new(user: &str, password: &str, before: Option<Login>) -> Result<Option<Login>> {
        let user = user.trim();
        let password =
            if password.is_empty() { before.map(|l| l.password).unwrap_or_default() } else { password.into() };
        match user {
            "" => Ok(None),
            _ if password.is_empty() => bail!(tr!("请填写密码", "Enter a password")),
            _ if user.contains(':') => bail!(tr!("用户名不能有冒号", "The user name cannot contain a colon")),
            _ => Ok(Some(Login { user: user.into(), password })),
        }
    }

    /// As the kernel's proxies have it.
    pub(crate) fn users(&self) -> Value {
        json!([{ "username": self.user, "password": self.password }])
    }
}

/// Notes in a template what [`open`] is to do. Only a TUN can take what other devices send on, and
/// nobody can ask those for a `login`.
pub fn share(template: &mut Value, share: Share, addresses: &[Ipv4Addr], login: Option<&Login>) {
    let has_tun = template["inbounds"].as_array().is_some_and(|all| all.iter().any(|i| i["type"] == "tun"));
    if share != Share::Off && !addresses.is_empty() {
        template[KEY] =
            json!({ "addresses": addresses, "gateway": share == Share::Gateway && has_tun, "login": login });
    }
}

/// Who comes from other devices, as rules have it: `None` when none can. Listens on the addresses of this Mac in its networks, and not on all there are: other programs may
/// have the same port on `127.0.0.1`.
pub(crate) fn open(config: &mut Value) -> Result<Option<Value>> {
    let Some(wanted) = config.as_object_mut().and_then(|c| c.shift_remove(KEY)) else { return Ok(None) };
    let port = options::port(config).context(tr!("模板中没有 mixed 入站", "The template has no mixed inbound"))?;
    let is_gateway = wanted["gateway"] == true;
    let addresses: Vec<&str> = wanted["addresses"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let mut inbounds = config["inbounds"].as_array().cloned().unwrap_or_default();
    let tuns: Vec<Value> = inbounds.iter().filter(|i| i["type"] == "tun").map(|i| i["tag"].clone()).collect();

    let mut from: Vec<Value> = vec![];
    let mut names: Vec<Value> = vec![];
    for address in addresses {
        let tag = format!("{MARK}{address}");
        let mut proxy = json!({ "type": "mixed", "tag": tag, "listen": address, "listen_port": port });
        if let Ok(login) = Login::deserialize(&wanted["login"]) {
            proxy["users"] = login.users();
        }
        inbounds.push(proxy);
        from.push(json!(tag));
        if is_gateway {
            let tag = format!("{MARK}dns-{address}");
            inbounds.push(json!({ "type": "direct", "tag": tag, "listen": address, "listen_port": 53 }));
            names.push(json!(tag));
        }
    }
    from.extend(names.iter().cloned());
    // What this Mac sends itself comes through a TUN too.
    let own: Vec<Value> = inbounds.iter().filter(|i| i["type"] == "tun").flat_map(|i| strings(&i["address"])).collect();
    if is_gateway {
        from.extend(tuns);
    }
    let guests = json!([{ "inbound": from }, { "source_ip_cidr": own, "invert": true }]);
    // The system passes on what comes from anywhere, so a Mac with a public address would serve the
    // internet. `invert` turns around all of its rule, so the inbounds are in another.
    let mut rules = vec![json!({
        "type": "logical", "mode": "and", "action": "reject",
        "rules": [{ "inbound": from }, { "ip_version": 4 }, { "source_ip_cidr": PRIVATE, "invert": true }],
    })];
    if !names.is_empty() {
        rules.push(json!({ "inbound": names, "action": "hijack-dns" }));
    }
    config["inbounds"] = Value::Array(inbounds);
    config::put_first(config, rules);
    Ok(Some(if own.is_empty() { json!([guests[0]]) } else { guests }))
}

/// Keeps what comes from `guests` from programs of this Mac that only listen to it: the kernel would connect
/// there in their name. A name tells where it leads only once it is looked up. That is done for what goes
/// directly, right before the rules that send it there: a node finds its own answer.
///
/// `own` is what they are kept from.
pub(crate) fn keep_out(config: &mut Value, guests: &Value, own: &Value) -> Result<()> {
    let with = |more: Value, action: Value| {
        let conditions: Vec<Value> = guests.as_array().cloned().unwrap_or_default().into_iter().chain([more]).collect();
        let mut rule = json!({ "type": "logical", "mode": "and", "rules": conditions });
        rule.as_object_mut().into_iter().zip(action.as_object()).for_each(|(r, a)| r.extend(a.clone()));
        rule
    };
    let refuse = || with(own.clone(), json!({ "action": "reject" }));
    let resolver = config["route"]["default_domain_resolver"].clone();
    let mut look_up = json!({ "action": "resolve" });
    if let Some(server) = resolver.as_str().or(resolver["server"].as_str()) {
        look_up["server"] = json!(server);
    }
    // One that is known already, as that of the user's own names, stays.
    let unknown = in_no_network();
    let steps = |conditions: Vec<Value>| {
        let what = if conditions.is_empty() {
            unknown.clone()
        } else {
            let any = json!({ "type": "logical", "mode": "or", "rules": conditions });
            json!({ "type": "logical", "mode": "and", "rules": [unknown.clone(), any] })
        };
        [with(what, look_up.clone()), refuse()]
    };
    let direct: Vec<Value> = config["outbounds"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|o| o["type"] == "direct")
        .map(|o| o["tag"].clone())
        .collect();
    let is_direct = direct.contains(&config["route"]["final"]);
    let mut all = vec![refuse()];
    let mut run: Vec<Value> = vec![];
    let flush = |run: &mut Vec<Value>, all: &mut Vec<Value>| {
        if !run.is_empty() {
            all.extend(steps(run.iter().map(rules::bare).collect()));
            all.append(run);
        }
    };
    for rule in std::mem::take(rules::rules_mut(config)?) {
        if direct.contains(&rule["outbound"]) && !config::is_own_port(&rule) {
            run.push(rule);
        } else {
            flush(&mut run, &mut all);
            all.push(rule);
        }
    }
    flush(&mut run, &mut all);
    if is_direct {
        all.extend(steps(vec![]));
    }
    *rules::rules_mut(config)? = all;
    Ok(())
}

/// What a rule of [`open`] or [`keep_out`] refuses, in words.
pub(crate) fn describe(rule: &Value) -> Option<String> {
    let from = rule["rules"][0]["inbound"].as_array().into_iter().flatten().filter_map(Value::as_str);
    let is_from = from.into_iter().any(|tag| tag.starts_with(MARK));
    (is_from && rule["action"] == "reject")
        .then(|| tr!("局域网设备访问这台电脑", "Devices of the local network to this Mac"))
}

/// This Mac as the devices of its networks could ask for it.
pub(crate) fn itself() -> Value {
    let mut own = own_names();
    own["ip_cidr"] = LOOPBACK.iter().chain(&[MAPPED]).copied().collect();
    // Whoever asks a proxy can write `::1%lo0`, and no network has an address with a zone.
    let zoned = json!({ "type": "logical", "mode": "and", "rules": [{ "ip_version": 6 }, in_no_network()] });
    json!({ "type": "logical", "mode": "or", "rules": [own, zoned] })
}

/// What has no address yet, or one with a zone.
fn in_no_network() -> Value {
    json!({ "ip_cidr": ["0.0.0.0/0", "::/0"], "invert": true })
}

/// The names this Mac has for itself.
pub(crate) fn own_names() -> Value {
    json!({ "domain": ["localhost"], "domain_suffix": [".localhost"] })
}

fn strings(value: &Value) -> Vec<Value> {
    value.as_array().cloned().unwrap_or_else(|| value.as_str().map(|text| json!(text)).into_iter().collect())
}

/// The first address of the network of `length` bits that an address is in; `None` when it has not as many.
pub(crate) fn first(address: IpAddr, length: u8) -> Option<IpAddr> {
    let length = u32::from(length);
    Some(match address {
        IpAddr::V4(a) => {
            let rest = u32::BITS.checked_sub(length)?;
            Ipv4Addr::from_bits(a.to_bits() & u32::MAX.checked_shl(rest).unwrap_or(0)).into()
        }
        IpAddr::V6(a) => {
            let rest = u128::BITS.checked_sub(length)?;
            Ipv6Addr::from_bits(a.to_bits() & u128::MAX.checked_shl(rest).unwrap_or(0)).into()
        }
    })
}

/// The addresses of this Mac in private networks, by cable or Wi-Fi.
pub fn addresses() -> Vec<Ipv4Addr> {
    let own = all_addresses().into_iter().filter_map(|a| if let IpAddr::V4(a) = a { Some(a) } else { None });
    own.filter(Ipv4Addr::is_private).collect()
}

/// The private networks these are in, as `192.168.1.0/24`.
pub fn networks() -> Vec<String> {
    let all = interfaces("en").into_iter();
    let mut networks: Vec<String> = all
        .filter(|(a, _)| matches!(a, IpAddr::V4(a) if a.is_private()))
        .filter_map(|(address, length)| Some(format!("{}/{length}", first(address, length)?)))
        .collect();
    networks.dedup();
    networks
}

/// All of them by cable or Wi-Fi, but for those that say nothing of a network: every port has one.
pub fn all_addresses() -> Vec<IpAddr> {
    of_interfaces("en")
}

/// All that lead to this Mac, also those it only has for virtual machines or a VPN.
pub fn own_addresses() -> Vec<IpAddr> {
    of_interfaces("")
}

fn of_interfaces(prefix: &str) -> Vec<IpAddr> {
    let mut all: Vec<IpAddr> = interfaces(prefix).into_iter().map(|(address, _)| address).collect();
    all.dedup();
    all
}

/// The addresses of the interfaces whose names begin so, each with how many bits all of its network have in common.
fn interfaces(prefix: &str) -> Vec<(IpAddr, u8)> {
    let mut found: Vec<(IpAddr, u8)> = vec![];
    let mut all: *mut libc::ifaddrs = std::ptr::null_mut();
    // SAFETY: the list is only read, and between the calls that make and free it.
    unsafe {
        if libc::getifaddrs(&mut all) != 0 {
            return found;
        }
        let mut at = all;
        while let Some(interface) = at.as_ref() {
            at = interface.ifa_next;
            let is_up = interface.ifa_flags & libc::IFF_UP as u32 != 0;
            let name = CStr::from_ptr(interface.ifa_name).to_bytes();
            let family = interface.ifa_addr.as_ref().map(|a| i32::from(a.sa_family));
            if !is_up || !name.starts_with(prefix.as_bytes()) {
                continue;
            }
            if family == Some(libc::AF_INET) {
                let address = &*interface.ifa_addr.cast::<libc::sockaddr_in>();
                let mask = interface.ifa_netmask.cast::<libc::sockaddr_in>().as_ref();
                let length = mask.map_or(32, |m| m.sin_addr.s_addr.count_ones());
                found.push((Ipv4Addr::from(u32::from_be(address.sin_addr.s_addr)).into(), length as u8));
            } else if family == Some(libc::AF_INET6) {
                let address = &*interface.ifa_addr.cast::<libc::sockaddr_in6>();
                // Nobody asks for the network of one.
                found.push((Ipv6Addr::from(address.sin6_addr.s6_addr).into(), 128));
            }
        }
        libc::freeifaddrs(all);
    }
    found.retain(|(a, _)| match a {
        IpAddr::V4(a) => !a.is_link_local(),
        IpAddr::V6(a) => !a.is_unicast_link_local(),
    });
    found.sort();
    found.dedup();
    found
}

/// Whether a network gives out addresses for IPv6, as this Mac has one of the internet there by what `ifconfig` says
/// of the interface. Without one, others can still have theirs: this Mac may not ask for any.
pub fn has_ipv6(said: &str) -> bool {
    let addresses = said.lines().filter_map(|line| line.trim().strip_prefix("inet6 ")?.split_whitespace().next());
    addresses.filter_map(|a| a.parse::<Ipv6Addr>().ok()).any(is_public)
}

/// Whether an address is one of the internet.
fn is_public(address: Ipv6Addr) -> bool {
    address.segments()[0] & 0xe000 == 0x2000
}

/// Whether this Mac has one by cable or Wi-Fi, where others can reach it without a router that translates.
pub fn has_public_ipv6() -> bool {
    all_addresses().into_iter().any(|a| matches!(a, IpAddr::V6(a) if is_public(a)))
}

/// Whether the system passes on what other devices send through this Mac.
pub fn is_forwarding() -> bool {
    let (mut value, mut size): (libc::c_int, _) = (0, size_of::<libc::c_int>());
    // SAFETY: the value is as large as said, and nothing is written to the system.
    let result = unsafe {
        libc::sysctlbyname(
            c"net.inet.ip.forwarding".as_ptr(),
            (&raw mut value).cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    result == 0 && value != 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use config::is_added;

    fn opened(kind: Share, tun: bool) -> Value {
        let mut template = json!({
            "inbounds": [{ "type": "mixed", "tag": "in", "listen": "127.0.0.1", "listen_port": 7890 }],
            "outbounds": [],
            "route": { "rules": [{ "action": "sniff" }] },
        });
        if tun {
            template["inbounds"].as_array_mut().unwrap().push(json!({ "type": "tun", "tag": "tun" }));
        }
        let login = Login { user: "tv".into(), password: "secret".into() };
        share(&mut template, kind, &[Ipv4Addr::new(192, 168, 1, 5)], Some(&login));
        assert_eq!(open(&mut template).unwrap().is_some(), kind != Share::Off);
        assert!(template.get(KEY).is_none());
        template
    }

    #[test]
    fn listens_where_devices_are() {
        assert_eq!(opened(Share::Off, true)["inbounds"].as_array().unwrap().len(), 2);
        let config = opened(Share::Proxy, true);
        let inbounds = config["inbounds"].as_array().unwrap();
        assert_eq!(
            (inbounds.len(), &inbounds[2]["listen"], &inbounds[2]["listen_port"]),
            (3, &json!("192.168.1.5"), &json!(7890))
        );
        // This Mac's own programs need none.
        assert_eq!((inbounds[0].get("users"), &inbounds[2]["users"][0]["username"]), (None, &json!("tv")));
        let rules = config["route"]["rules"].as_array().unwrap();
        assert_eq!((rules.len(), &rules[0]["rules"][0]["inbound"]), (2, &json!(["lan-192.168.1.5"])));
        assert!(is_added(&rules[0]) && !is_added(&rules[1]));
    }

    #[test]
    fn is_a_gateway_only_with_a_tun() {
        assert_eq!(opened(Share::Gateway, false), opened(Share::Proxy, false));
        let config = opened(Share::Gateway, true);
        let dns = &config["inbounds"][3];
        assert_eq!(
            (&dns["type"], &dns["listen"], &dns["listen_port"]),
            (&json!("direct"), &json!("192.168.1.5"), &json!(53))
        );
        let rules = config["route"]["rules"].as_array().unwrap();
        assert_eq!(rules[0]["rules"][0]["inbound"], json!(["lan-192.168.1.5", "lan-dns-192.168.1.5", "tun"]));
        assert_eq!(rules[1], json!({ "inbound": ["lan-dns-192.168.1.5"], "action": "hijack-dns" }));
        assert!(is_added(&rules[0]) && is_added(&rules[1]));
    }

    #[test]
    fn keeps_a_password_that_is_not_typed_again() {
        let had = || Some(Login { user: "a".into(), password: "old".into() });
        let login = |user: &str, password: &str| Login { user: user.into(), password: password.into() };
        assert_eq!(Login::new(" b ", "", had()).unwrap(), Some(login("b", "old")));
        assert_eq!(Login::new("b", "new", had()).unwrap(), Some(login("b", "new")));
        assert_eq!(Login::new("", "", had()).unwrap(), None);
        assert!(Login::new("b", "", None).is_err() && Login::new("a:b", "c", None).is_err());
    }

    #[test]
    fn knows_a_network_with_ipv6() {
        let near = "en0: flags=8863<UP> mtu 1500\n\tinet6 fe80::1%en0 prefixlen 64 secured scopeid 0xf\n\t\
                    inet 192.168.1.2 netmask 0xffffff00 broadcast 192.168.1.255\n\tinet6 fd00::1 prefixlen 64\n";
        assert!(!has_ipv6(near) && !has_ipv6(""));
        assert!(has_ipv6(&format!("{near}\tinet6 2001:db8::1 prefixlen 64 autoconf secured\n")));
    }

    #[test]
    fn finds_only_private_addresses() {
        assert!(addresses().iter().all(|a| a.is_private()));
        // Those of all interfaces have them too, and more.
        let own = own_addresses();
        assert!(own.contains(&Ipv4Addr::LOCALHOST.into()) && all_addresses().iter().all(|a| own.contains(a)));
    }
}
