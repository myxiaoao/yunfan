//! What other devices of the network may use.

use crate::{journal, kernel, settings};
use anyhow::bail;
use core_lib::lan::{self, Login, Share};
use std::io::ErrorKind;
use std::net::UdpSocket;
use std::path::Path;
use std::process::Command;

/// Has the system pass on, or not, what other devices send through this Mac. It asks for a password.
const FORWARD: &str = r#"on run argv
do shell script "/usr/sbin/sysctl -w net.inet.ip.forwarding=" & item 1 of argv with prompt (item 2 of argv) with administrator privileges
end run"#;

pub fn set(dir: &Path, share: Share) -> anyhow::Result<()> {
    let before = settings::load(dir)?;
    if share == Share::Gateway {
        if !before.tun {
            bail!("作为网关需要先开启 TUN 模式");
        }
        if before.share != Share::Gateway {
            check_dns_port()?;
        }
        if !lan::is_forwarding() {
            forward(true)?;
            settings::change(dir, |s| s.forwards = true)?;
        }
    } else if before.forwards {
        // A restart of the Mac turned it off already.
        if lan::is_forwarding() {
            forward(false)?;
        }
        settings::change(dir, |s| s.forwards = false)?;
    }
    settings::change(dir, |s| s.share = share)?;
    journal::info(match share {
        Share::Off => "不再对局域网设备开放",
        Share::Proxy => "向局域网设备开放代理端口",
        Share::Gateway => "作为局域网设备的网关",
    });
    kernel::apply(dir).inspect_err(|_| {
        let _ = settings::change(dir, |s| s.share = before.share);
        let _ = kernel::apply(dir);
    })
}

/// Has the proxy port ask other devices for a name and a password, or nobody with an empty name.
pub fn set_login(dir: &Path, user: &str, password: &str) -> anyhow::Result<()> {
    let before = settings::load(dir)?.login;
    let password = match password {
        "" => before.map(|l| l.password).unwrap_or_default(),
        new => new.to_owned(),
    };
    if !user.is_empty() && password.is_empty() {
        bail!("请填写密码");
    }
    if user.contains(':') {
        bail!("用户名不能有冒号");
    }
    let login = (!user.is_empty()).then(|| Login { user: user.to_owned(), password });
    settings::change(dir, |s| s.login = login)?;
    kernel::apply(dir)
}

/// The kernel would not start with a port that another program has.
fn check_dns_port() -> anyhow::Result<()> {
    let is_taken = |a| UdpSocket::bind((a, 53)).is_err_and(|e| e.kind() == ErrorKind::AddrInUse);
    if lan::addresses().into_iter().any(is_taken) {
        bail!("DNS 端口 53 已被其他软件占用，例如“互联网共享”");
    }
    Ok(())
}

fn forward(on: bool) -> anyhow::Result<()> {
    let why = if on {
        "允许转发局域网设备的流量，用于网关。"
    } else {
        "恢复系统设置，不再转发局域网设备的流量。"
    };
    let output = Command::new("/usr/bin/osascript").args(["-e", FORWARD, if on { "1" } else { "0" }, why]).output()?;
    if lan::is_forwarding() != on {
        let error = String::from_utf8_lossy(&output.stderr);
        // -128 is the user's Cancel.
        if error.contains("-128") {
            bail!("已取消");
        }
        bail!("无法修改系统设置：{}", error.trim());
    }
    Ok(())
}
