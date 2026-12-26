//! Lets other devices of the local network use the kernel: its proxy port, or all of it as their gateway.

use crate::config;
use crate::options;
use crate::tr;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::ffi::CStr;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

const KEY: &str = "lan";
/// What the tags of its inbounds begin with.
pub(crate) const MARK: &str = "lan-";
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

/// Whether devices can come. Listens on the addresses of this Mac in its networks, and not on all there are: other programs may
/// have the same port on `127.0.0.1`.
pub(crate) fn open(config: &mut Value) -> Result<bool> {
    let Some(wanted) = config.as_object_mut().and_then(|c| c.shift_remove(KEY)) else { return Ok(false) };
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
    if is_gateway {
        from.extend(tuns);
    }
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
    Ok(true)
}

/// The addresses of this Mac in private networks, by cable or Wi-Fi.
pub fn addresses() -> Vec<Ipv4Addr> {
    let own = all_addresses().into_iter().filter_map(|a| if let IpAddr::V4(a) = a { Some(a) } else { None });
    own.filter(Ipv4Addr::is_private).collect()
}

/// All of them by cable or Wi-Fi, but for those that say nothing of a network: every port has one.
pub fn all_addresses() -> Vec<IpAddr> {
    let mut found: Vec<IpAddr> = vec![];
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
            if !is_up || !name.starts_with(b"en") {
                continue;
            }
            if family == Some(libc::AF_INET) {
                let address = &*interface.ifa_addr.cast::<libc::sockaddr_in>();
                found.push(Ipv4Addr::from(u32::from_be(address.sin_addr.s_addr)).into());
            } else if family == Some(libc::AF_INET6) {
                let address = &*interface.ifa_addr.cast::<libc::sockaddr_in6>();
                found.push(Ipv6Addr::from(address.sin6_addr.s6_addr).into());
            }
        }
        libc::freeifaddrs(all);
    }
    found.retain(|a| match a {
        IpAddr::V4(a) => !a.is_link_local(),
        IpAddr::V6(a) => !a.is_unicast_link_local(),
    });
    found.sort();
    found.dedup();
    found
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
        assert_eq!(open(&mut template).unwrap(), kind != Share::Off);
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
    fn finds_only_private_addresses() {
        assert!(addresses().iter().all(|a| a.is_private()));
    }
}
