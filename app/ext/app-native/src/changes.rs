//! What the log says of a change of the settings that decide where traffic goes and who gets in: when something is
//! wrong, it matters since when.

use crate::settings::Settings;
use core_lib::tr;

pub fn between(before: &Settings, now: &Settings) -> Vec<String> {
    let switches = [
        (before.tun, now.tun, tr!("TUN 模式", "TUN mode")),
        (before.block_ipv6, now.block_ipv6, tr!("拦截 IPv6", "Block IPv6")),
        (before.public_dns, now.public_dns, tr!("使用公共 DNS", "Use public DNS")),
        (before.system_proxy, now.system_proxy, tr!("系统代理", "System proxy")),
        (before.tailscale, now.tailscale, "Tailscale".to_owned()),
        (before.tailscale_routes, now.tailscale_routes, tr!("Tailscale 子网路由", "Tailscale subnet routes")),
        (before.tailscale_exit, now.tailscale_exit, tr!("用作 Tailscale 出口节点", "Use as a Tailscale exit node")),
    ];
    let switched = switches.into_iter().filter(|(was, is, _)| was != is).map(|(_, is_on, name)| {
        if is_on {
            tr!("{name}：已打开", "{name}: turned on")
        } else {
            tr!("{name}：已关闭", "{name}: turned off")
        }
    });
    let mut ports: Vec<u16> = before.tailscale_ports.iter().chain(&now.tailscale_ports).copied().collect();
    ports.sort_unstable();
    ports.dedup();
    let opened = ports.into_iter().filter(|port| who(before, *port) != who(now, *port)).map(|port| {
        let who = who(now, port);
        tr!("Tailscale 端口 {port}：{who}", "Tailscale port {port}: {who}")
    });
    let shared = (before.tailscale_networks != now.tailscale_networks).then(|| match &now.tailscale_networks[..] {
        [] => tr!("Tailscale 不再共享网段", "Tailscale: no networks shared any more"),
        all => tr!("Tailscale 共享网段 {}", "Tailscale: shares the networks {}", all.join(" ")),
    });
    switched.chain(opened).chain(shared).collect()
}

/// Who may connect to a port. Names are in quotes, by which a report for others leaves them out.
fn who(settings: &Settings, port: u16) -> String {
    let is_open = settings.tailscale_ports.contains(&port);
    match settings.tailscale_only.get(&port).filter(|_| is_open) {
        _ if !is_open => tr!("不再开放", "closed"),
        None => tr!("对所有设备开放", "open to all devices"),
        Some(guests) if guests.is_empty() => tr!("不对任何设备开放", "open to no device"),
        Some(guests) => {
            let names: String = guests.iter().map(|g| tr!("「{}」", "“{}”", g.name)).collect();
            tr!("只对{names}开放", "only open to {names}")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_lib::log::scrub;
    use core_lib::tailscale::Guest;

    #[test]
    fn tells_who_may_get_in_since_when() {
        let guest = |name: &str| Guest { name: name.into(), addresses: vec![] };
        let before = Settings { tailscale_ports: vec![22, 5900, 5901], ..Settings::default() };
        assert!(between(&before, &before.clone()).is_empty());
        let mut now = before.clone();
        (now.tun, now.tailscale_exit, now.font) = (true, true, "Menlo".into());
        now.tailscale_ports = vec![80, 5900, 5901];
        now.tailscale_only = [(5900, vec![guest("phone"), guest("nas")]), (5901, vec![])].into();
        now.tailscale_networks = vec!["10.0.0.0/8".into()];
        let told = between(&before, &now);
        assert_eq!(told[..2], ["TUN 模式：已打开", "用作 Tailscale 出口节点：已打开"]);
        assert_eq!(told[2..4], ["Tailscale 端口 22：不再开放", "Tailscale 端口 80：对所有设备开放"]);
        assert_eq!(
            told[4..6],
            ["Tailscale 端口 5900：只对「phone」「nas」开放", "Tailscale 端口 5901：不对任何设备开放"]
        );
        assert_eq!(told[6..], ["Tailscale 共享网段 10.0.0.0/8"]);
        assert!(!scrub(&told[4], &[]).contains("phone") && !scrub(&told[6], &[]).contains("10.0"));
        assert_eq!(between(&now, &before).len(), told.len());
    }
}
