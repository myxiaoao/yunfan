//! What other devices of the network may use.

use crate::{journal, kernel, settings};
use anyhow::bail;
use core_lib::lan::{self, Login, Share};
use core_lib::tr;
use std::io::ErrorKind;
use std::net::UdpSocket;
use std::path::Path;
use std::process::Command;

/// Has the system pass on, or not, what other devices send through this Mac. It asks for a password.
const FORWARD: &str = r#"on run argv
do shell script "/usr/sbin/sysctl -w net.inet.ip.forwarding=" & item 1 of argv with prompt (item 2 of argv) with administrator privileges
end run"#;

/// The kernel comes first: when it does not go on with it, the system was not touched, and the user is asked
/// for no password.
pub fn set(dir: &Path, share: Share) -> anyhow::Result<()> {
    let before = settings::load(dir)?;
    if share == Share::Gateway {
        if !before.tun {
            bail!(tr!("作为网关需要先开启 TUN 模式", "Turn on TUN mode before acting as gateway"));
        }
        if before.share != Share::Gateway {
            check_dns_port()?;
        }
    }
    settings::change(dir, |s| s.share = share)?;
    kernel::apply(dir).and_then(|()| follow(dir, share, before.forwards)).inspect_err(|_| {
        let back = settings::change(dir, |s| s.share = before.share).and_then(|()| kernel::apply(dir));
        let _ = journal::failed(&tr!("局域网共享没有改回去", "LAN sharing could not be changed back"), back);
    })?;
    journal::info(&match share {
        Share::Off => tr!("不再对局域网设备开放", "No longer open to LAN devices"),
        Share::Proxy => tr!("向局域网设备开放代理端口", "Opened the proxy port to LAN devices"),
        Share::Gateway => tr!("作为局域网设备的网关", "Acting as gateway for LAN devices"),
    });
    Ok(())
}

/// Has the system pass traffic on for a gateway, and not any more when it did so only for that.
fn follow(dir: &Path, share: Share, did: bool) -> anyhow::Result<()> {
    if share == Share::Gateway && !lan::is_forwarding() {
        forward(true)?;
        return settings::change(dir, |s| s.forwards = true);
    }
    if share != Share::Gateway && did {
        // A restart of the Mac turned it off already.
        if lan::is_forwarding() {
            forward(false)?;
        }
        return settings::change(dir, |s| s.forwards = false);
    }
    Ok(())
}

/// Has the proxy port ask other devices for a name and a password, or nobody with an empty name.
pub fn set_login(dir: &Path, user: &str, password: &str) -> anyhow::Result<()> {
    let login = Login::new(user, password, settings::load(dir)?.login)?;
    settings::put_to_use(dir, |s| s.login = login)
}

/// The kernel would not start with a port that another program has.
fn check_dns_port() -> anyhow::Result<()> {
    let is_taken = |a| UdpSocket::bind((a, 53)).is_err_and(|e| e.kind() == ErrorKind::AddrInUse);
    if lan::addresses().into_iter().any(is_taken) {
        bail!(tr!(
            "DNS 端口 53 已被其他软件占用，例如“互联网共享”",
            "Another app uses DNS port 53, such as Internet Sharing"
        ));
    }
    Ok(())
}

fn forward(on: bool) -> anyhow::Result<()> {
    let why = if on {
        tr!(
            "允许转发局域网设备的流量，用于网关。",
            "Yunfan wants to forward the traffic of LAN devices, to act as their gateway."
        )
    } else {
        tr!(
            "恢复系统设置，不再转发局域网设备的流量。",
            "Yunfan wants to restore the system setting and no longer forward the traffic of LAN devices."
        )
    };
    let output = Command::new("/usr/bin/osascript").args(["-e", FORWARD, if on { "1" } else { "0" }, &why]).output()?;
    if lan::is_forwarding() != on {
        let error = String::from_utf8_lossy(&output.stderr);
        // -128 is the user's Cancel.
        if error.contains("-128") {
            bail!(tr!("已取消", "Cancelled"));
        }
        bail!(tr!("无法修改系统设置：{}", "Could not change the system setting: {}", error.trim()));
    }
    Ok(())
}
