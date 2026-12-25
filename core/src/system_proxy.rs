//! The system's own proxy settings, which programs follow without a TUN.

use anyhow::{Context, Result, bail};
use std::process::{Command, Stdio};

pub(crate) const TOOL: &str = "/usr/sbin/networksetup";
const HOST: &str = "127.0.0.1";
/// The names `networksetup` has for a web, a secure web and a SOCKS proxy.
const KINDS: [&str; 3] = ["webproxy", "securewebproxy", "socksfirewallproxy"];

/// The proxy for the web that the system has now, whoever set it, as an address.
pub fn current() -> Option<String> {
    let output = Command::new("/usr/sbin/scutil").arg("--proxy").output().ok()?;
    parse_current(&String::from_utf8_lossy(&output.stdout))
}

/// Whether that is ours.
pub fn is_current(port: u16) -> bool {
    current() == Some(format!("http://{HOST}:{port}"))
}

fn parse_current(text: &str) -> Option<String> {
    let value = |key: &str| {
        text.lines().filter_map(|l| l.split_once(" : ")).find(|(k, _)| k.trim() == key).map(|(_, v)| v.trim())
    };
    let of = |kind: &str| {
        let is_on = value(&format!("{kind}Enable")) == Some("1");
        let (host, port) = (value(&format!("{kind}Proxy"))?, value(&format!("{kind}Port"))?);
        is_on.then(|| format!("http://{host}:{port}"))
    };
    of("HTTPS").or_else(|| of("HTTP"))
}

/// Turns the proxy on for every network service, so it holds when the network changes.
pub fn enable(port: u16, bypass: &[String]) -> Result<()> {
    for service in services()? {
        for kind in KINDS {
            run(&[&format!("-set{kind}"), &service, HOST, &port.to_string()])?;
        }
        let mut args = vec!["-setproxybypassdomains", &service];
        // The tool's word for an empty list.
        args.extend(if bypass.is_empty() { vec!["Empty"] } else { bypass.iter().map(String::as_str).collect() });
        run(&args)?;
    }
    Ok(())
}

/// Turns the proxy off where it still is ours: the user may have set another since.
pub fn disable(port: u16) -> Result<()> {
    for service in services()? {
        for kind in KINDS {
            if is_ours(&run(&[&format!("-get{kind}"), &service])?, port) {
                run(&[&format!("-set{kind}state"), &service, "off"])?;
            }
        }
    }
    Ok(())
}

/// The same without waiting, by a process that outlives this one.
pub fn disable_detached(port: u16) {
    let script = format!(
        r#"{TOOL} -listallnetworkservices | tail -n +2 | grep -v '^\*' | while read -r s; do
            for k in {}; do {TOOL} "-get$k" "$s" | tr '\n' ' ' |
            grep -q '^Enabled: Yes Server: {HOST} Port: {port} ' && {TOOL} "-set${{k}}state" "$s" off; done; done"#,
        KINDS.join(" ")
    );
    let quiet = Command::new("/bin/sh")
        .args(["-c", &script])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    drop(quiet);
}

fn services() -> Result<Vec<String>> {
    Ok(parse_services(&run(&["-listallnetworkservices"])?))
}

/// The first line explains that `*` marks a service that is off.
fn parse_services(text: &str) -> Vec<String> {
    text.lines().skip(1).filter(|l| !l.starts_with('*') && !l.is_empty()).map(str::to_owned).collect()
}

fn is_ours(text: &str, port: u16) -> bool {
    let has = |line: &str| text.lines().any(|l| l == line);
    has("Enabled: Yes") && has(&format!("Server: {HOST}")) && has(&format!("Port: {port}"))
}

pub(crate) fn run(args: &[&str]) -> Result<String> {
    let output = Command::new(TOOL).args(args).output().context("无法运行 networksetup")?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    // It tells some errors on its output, with a success.
    if !output.status.success() || text.starts_with("** Error") {
        bail!("修改系统的网络设置失败：{}", text.trim());
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_proxy_in_use() {
        let text =
            "<dictionary> {\n  HTTPEnable : 1\n  HTTPPort : 7890\n  HTTPProxy : 127.0.0.1\n  HTTPSEnable : 0\n}\n";
        assert_eq!(parse_current(text).as_deref(), Some("http://127.0.0.1:7890"));
        let both = text.replace("HTTPSEnable : 0", "HTTPSEnable : 1\n  HTTPSPort : 8080\n  HTTPSProxy : proxy.example");
        assert_eq!(parse_current(&both).as_deref(), Some("http://proxy.example:8080"));
        assert_eq!(parse_current(&text.replace("HTTPEnable : 1", "HTTPEnable : 0")), None);
    }

    #[test]
    fn reads_the_tool() {
        let text = "An asterisk (*) denotes that a network service is disabled.\nWi-Fi\n*Old LAN\nUSB 10/100 LAN\n";
        assert_eq!(parse_services(text), ["Wi-Fi", "USB 10/100 LAN"]);
        let ours = "Enabled: Yes\nServer: 127.0.0.1\nPort: 7890\nAuthenticated Proxy Enabled: 0\n";
        assert!(is_ours(ours, 7890));
        assert!(!is_ours(ours, 789));
        assert!(!is_ours(&ours.replace("Yes", "No"), 7890));
        assert!(!is_ours(&ours.replace("127.0.0.1", "10.0.0.1"), 7890));
    }
}
