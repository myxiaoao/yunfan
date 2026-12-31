//! The system's own proxy settings, which programs follow without a TUN.

use crate::tr;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::process::Command;

const TOOL: &str = "/usr/sbin/networksetup";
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

/// What the system had before it was led here, and what it was given.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Taken {
    /// The ports it was led to since, the last one in use.
    pub ports: Vec<u16>,
    bypass: Vec<String>,
    /// By the name of the network service.
    before: BTreeMap<String, Service>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Service {
    /// One for each of [`KINDS`]. The tool does not tell a password.
    proxies: [Proxy; 3],
    bypass: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Proxy {
    is_on: bool,
    server: String,
    port: u32,
}

impl Taken {
    /// Also reads the port alone, which is all an earlier version wrote.
    pub fn read(text: &str) -> Option<Self> {
        match text.trim().parse() {
            Ok(port) => Some(Self { ports: vec![port], ..Self::default() }),
            Err(_) => serde_json::from_str(text).ok(),
        }
    }

    fn is_ours(&self, proxy: &Proxy) -> bool {
        proxy.is_on && proxy.server == HOST && self.ports.iter().any(|p| u32::from(*p) == proxy.port)
    }
}

/// Turns the proxy on for every network service, so it holds when the network changes. Adds those it had not
/// changed yet to `taken`, and has `keep` store that first.
pub(crate) fn take(
    run: Tool,
    port: u16,
    bypass: &[String],
    taken: &mut Taken,
    keep: impl Fn(&Taken) -> Result<()>,
) -> Result<()> {
    taken.ports.retain(|p| *p != port);
    taken.ports.push(port);
    let services = parse_services(&run(&["-listallnetworkservices"])?, false);
    // The tool takes its time, and there are many.
    let read = std::thread::scope(|scope| {
        let asked: Vec<_> = services.iter().map(|s| scope.spawn(|| read(run, s))).collect();
        asked
            .into_iter()
            .map(|a| a.join().unwrap_or_else(|_| bail!(tr!("无法读取系统代理", "Could not read the system proxy"))))
            .collect::<Result<Vec<_>>>()
    })?;
    for (name, mut now) in services.iter().zip(read) {
        // Left by an earlier run, it is no setting of the user's.
        for proxy in now.proxies.iter_mut().filter(|p| taken.is_ours(p)) {
            *proxy = Proxy::default();
        }
        let Some(before) = taken.before.get_mut(name) else {
            taken.before.insert(name.clone(), now);
            continue;
        };
        // Another one that was set since is what is to come back.
        for (before, now) in before.proxies.iter_mut().zip(now.proxies).filter(|(_, now)| now.is_on) {
            *before = now;
        }
        if now.bypass != taken.bypass {
            before.bypass = now.bypass;
        }
    }
    taken.bypass = bypass.to_vec();
    keep(taken)?;
    services.iter().try_for_each(|service| lead(run, service, port, bypass))
}

/// The same for the services that came since, and leaves the others alone: what they have now somebody chose. Whether
/// there were any.
pub(crate) fn take_new(run: Tool, taken: &mut Taken, keep: impl Fn(&Taken) -> Result<()>) -> Result<bool> {
    let Some(port) = taken.ports.last().copied() else { return Ok(false) };
    let mut services = parse_services(&run(&["-listallnetworkservices"])?, false);
    services.retain(|name| !taken.before.contains_key(name));
    for name in &services {
        taken.before.insert(name.clone(), read(run, name)?);
    }
    if !services.is_empty() {
        keep(taken)?;
    }
    services.iter().try_for_each(|service| lead(run, service, port, &taken.bypass))?;
    Ok(!services.is_empty())
}

fn lead(run: Tool, service: &str, port: u16, bypass: &[String]) -> Result<()> {
    for kind in KINDS {
        run(&[&format!("-set{kind}"), service, HOST, &port.to_string()])?;
    }
    set_bypass(run, service, bypass)
}

/// Gives back what there was where it still is ours: the user may have set another since. What was given
/// back leaves `taken`; a service that is not there now stays for the day it is.
pub(crate) fn give_back(run: Tool, taken: &mut Taken) -> Result<()> {
    let there = parse_services(&run(&["-listallnetworkservices"])?, true);
    // An earlier version noted no services.
    let is_noted = !taken.before.is_empty();
    for name in &there {
        if is_noted && !taken.before.contains_key(name) {
            continue;
        }
        let before = taken.before.get(name).cloned().unwrap_or_default();
        let now = read(run, name)?;
        // Before the proxies, by which one that fails here is known the next time.
        if is_noted && now.proxies.iter().any(|p| taken.is_ours(p)) && now.bypass == taken.bypass {
            set_bypass(run, name, &before.bypass)?;
        }
        for (kind, (now, before)) in KINDS.iter().zip(now.proxies.iter().zip(&before.proxies)) {
            if !taken.is_ours(now) {
                continue;
            }
            if !before.server.is_empty() {
                run(&[&format!("-set{kind}"), name, &before.server, &before.port.to_string()])?;
            }
            if !before.is_on {
                run(&[&format!("-set{kind}state"), name, "off"])?;
            }
        }
        taken.before.remove(name);
    }
    Ok(())
}

/// Whether there is something left to give back.
pub(crate) fn is_left(taken: &Taken) -> bool {
    !taken.before.is_empty()
}

fn read(run: Tool, service: &str) -> Result<Service> {
    let proxy = |kind: &str| anyhow::Ok(parse_proxy(&run(&[&format!("-get{kind}"), service])?));
    let [web, secure, socks] = KINDS;
    Ok(Service {
        proxies: [proxy(web)?, proxy(secure)?, proxy(socks)?],
        bypass: parse_bypass(&run(&["-getproxybypassdomains", service])?),
    })
}

fn set_bypass(run: Tool, service: &str, hosts: &[String]) -> Result<()> {
    let mut args = vec!["-setproxybypassdomains", service];
    // The tool's word for an empty list.
    args.extend(if hosts.is_empty() { vec!["Empty"] } else { hosts.iter().map(String::as_str).collect() });
    run(&args).map(drop)
}

/// The first line explains that `*` marks a service that is off.
fn parse_services(text: &str, with_those_off: bool) -> Vec<String> {
    let lines = text.lines().skip(1).filter(|l| !l.is_empty() && (with_those_off || !l.starts_with('*')));
    lines.map(|l| l.strip_prefix('*').unwrap_or(l).to_owned()).collect()
}

fn parse_proxy(text: &str) -> Proxy {
    let value = |key: &str| text.lines().filter_map(|l| l.split_once(": ")).find(|(k, _)| *k == key).map(|(_, v)| v);
    Proxy {
        is_on: value("Enabled") == Some("Yes"),
        server: value("Server").unwrap_or_default().trim().to_owned(),
        port: value("Port").and_then(|p| p.trim().parse().ok()).unwrap_or_default(),
    }
}

/// One to a line, or a sentence when there are none.
fn parse_bypass(text: &str) -> Vec<String> {
    let lines = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.contains(' '));
    lines.map(str::to_owned).collect()
}

/// Runs `networksetup` with these words, or stands in for it in a test.
pub(crate) type Tool<'a> = &'a (dyn Fn(&[&str]) -> Result<String> + Sync);

pub(crate) fn run(args: &[&str]) -> Result<String> {
    let output =
        Command::new(TOOL).args(args).output().context(tr!("无法运行 networksetup", "Could not run networksetup"))?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    // It tells some errors on its output, with a success.
    if !output.status.success() || text.starts_with("** Error") {
        bail!(tr!("修改系统的网络设置失败：{}", "Could not change the network settings of macOS: {}", text.trim()));
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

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
        assert_eq!(parse_services(text, false), ["Wi-Fi", "USB 10/100 LAN"]);
        assert_eq!(parse_services(text, true), ["Wi-Fi", "Old LAN", "USB 10/100 LAN"]);
        let proxy = parse_proxy("Enabled: Yes\nServer: 127.0.0.1\nPort: 7890\nAuthenticated Proxy Enabled: 0\n");
        assert_eq!(proxy, Proxy { is_on: true, server: HOST.into(), port: 7890 });
        assert_eq!(parse_proxy("Enabled: No\nServer: \nPort: 0\n"), Proxy::default());
        assert!(parse_bypass("There aren't any bypass domains set on Wi-Fi.\n").is_empty());
        assert_eq!(parse_bypass("*.local\n10.0.0.0/8\n"), ["*.local", "10.0.0.0/8"]);
        // An earlier version wrote the port alone.
        assert_eq!(Taken::read("7890").unwrap().ports, [7890]);
        let taken = Taken { ports: vec![1, 2], ..Taken::default() };
        assert_eq!(Taken::read(&serde_json::to_string(&taken).unwrap()), Some(taken));
    }

    /// A Mac with these settings, as `networksetup` tells of them and changes them.
    struct Mac(Mutex<BTreeMap<String, (bool, Service)>>);

    impl Mac {
        fn run(&self, args: &[&str]) -> Result<String> {
            let mut all = self.0.lock().unwrap();
            if args == ["-listallnetworkservices"] {
                let line = |(name, (is_on, _)): (&String, &(bool, Service))| {
                    format!("{}{name}\n", if *is_on { "" } else { "*" })
                };
                return Ok("About\n".to_owned() + &all.iter().map(line).collect::<String>());
            }
            let Some((_, service)) = all.get_mut(args[1]) else { bail!("no {}", args[1]) };
            let kind = KINDS.iter().position(|k| args[0].trim_end_matches("state")[4..] == **k);
            match (args[0], kind) {
                ("-getproxybypassdomains", _) if service.bypass.is_empty() => return Ok("There aren't any.\n".into()),
                ("-getproxybypassdomains", _) => return Ok(service.bypass.join("\n")),
                ("-setproxybypassdomains", _) if args[2] == "Empty" => service.bypass.clear(),
                ("-setproxybypassdomains", _) => service.bypass = args[2..].iter().map(|a| a.to_string()).collect(),
                (word, Some(kind)) if word.starts_with("-get") => {
                    let p = &service.proxies[kind];
                    return Ok(format!(
                        "Enabled: {}\nServer: {}\nPort: {}\n",
                        if p.is_on { "Yes" } else { "No" },
                        p.server,
                        p.port
                    ));
                }
                (word, Some(kind)) if word.ends_with("state") => service.proxies[kind].is_on = args[2] == "on",
                (_, Some(kind)) => {
                    service.proxies[kind] = Proxy { is_on: true, server: args[2].into(), port: args[3].parse()? }
                }
                _ => bail!("no such word"),
            }
            Ok(String::new())
        }
    }

    #[test]
    fn gives_back_what_there_was() {
        let proxy = |is_on, server: &str| Proxy { is_on, server: server.into(), port: 8080 };
        let work = Service {
            proxies: [proxy(true, "proxy.example"), proxy(false, "old.example"), Proxy::default()],
            bypass: vec!["*.work.example".into()],
        };
        let before: BTreeMap<_, _> = [("Wi-Fi", work.clone()), ("LAN", Service::default()), ("USB", work)]
            .map(|(n, s)| (n.to_owned(), (true, s)))
            .into();
        let mac = Mac(Mutex::new(before.clone()));
        let run = |args: &[&str]| mac.run(args);
        let mut taken = Taken::default();
        let own = vec!["*.local".to_owned()];
        take(&run, 7890, &own, &mut taken, |_| Ok(())).unwrap();
        assert!(
            mac.0.lock().unwrap().values().all(|(_, s)| s.proxies.iter().all(|p| p.server == HOST) && s.bypass == own)
        );
        // Another port, and the same again, forget nothing. What the user set since is what comes back.
        run(&["-setsocksfirewallproxy", "LAN", "new.example", "8080"]).unwrap();
        for port in [7891, 7891] {
            take(&run, port, &own, &mut taken, |_| Ok(())).unwrap();
        }
        let mut before = before;
        before.get_mut("LAN").unwrap().1.proxies[2] = proxy(true, "new.example");
        // One is off by then, and one is not there: that waits.
        mac.0.lock().unwrap().get_mut("LAN").unwrap().0 = false;
        let usb = mac.0.lock().unwrap().remove("USB").unwrap();
        give_back(&run, &mut taken).unwrap();
        // The tool leaves an address behind that is off.
        let now = |name: &str| {
            let mut service = mac.0.lock().unwrap()[name].1.clone();
            for proxy in service.proxies.iter_mut().filter(|p| !p.is_on && p.server == HOST) {
                *proxy = Proxy::default();
            }
            service
        };
        assert_eq!((now("Wi-Fi"), now("LAN")), (before["Wi-Fi"].1.clone(), before["LAN"].1.clone()));
        assert!(is_left(&taken));
        mac.0.lock().unwrap().insert("USB".into(), usb);
        give_back(&run, &mut taken).unwrap();
        assert_eq!(now("USB"), before["USB"].1);
        assert!(!is_left(&taken));
    }

    #[test]
    fn takes_a_service_that_came_later() {
        let mac = Mac(Mutex::new([("Wi-Fi".to_owned(), (true, Service::default()))].into()));
        let run = |args: &[&str]| mac.run(args);
        let mut taken = Taken::default();
        take(&run, 7890, &["*.local".into()], &mut taken, |_| Ok(())).unwrap();
        assert!(!take_new(&run, &mut taken, |_| Ok(())).unwrap());
        run(&["-setwebproxy", "Wi-Fi", "other.example", "1"]).unwrap();
        mac.0.lock().unwrap().insert("USB".into(), (true, Service::default()));
        assert!(take_new(&run, &mut taken, |_| Ok(())).unwrap());
        let server = |name: &str| mac.0.lock().unwrap()[name].1.proxies[0].clone();
        assert_eq!((server("USB").server.as_str(), server("USB").port), (HOST, 7890));
        // What another program set stays.
        assert_eq!(server("Wi-Fi").server, "other.example");
        give_back(&run, &mut taken).unwrap();
        assert!(!server("USB").is_on && !is_left(&taken));
    }

    #[test]
    fn goes_on_where_giving_back_failed() {
        let own = Service { bypass: vec!["*.work.example".into()], ..Service::default() };
        let mac = Mac(Mutex::new([("Wi-Fi".to_owned(), (true, own.clone()))].into()));
        let mut taken = Taken::default();
        take(&|args| mac.run(args), 7890, &["*.local".into()], &mut taken, |_| Ok(())).unwrap();
        // Whichever word fails, the next try makes up for it.
        for word in ["-setproxybypassdomains", "-setsocksfirewallproxystate"] {
            let busy = |args: &[&str]| if args[0] == word { bail!("busy") } else { mac.run(args) };
            assert!(give_back(&busy, &mut taken).is_err() && is_left(&taken), "{word}");
        }
        give_back(&|args| mac.run(args), &mut taken).unwrap();
        let now = mac.0.lock().unwrap()["Wi-Fi"].1.clone();
        assert!(now.bypass == own.bypass && now.proxies.iter().all(|p| !p.is_on) && !is_left(&taken));
    }

    #[test]
    fn leaves_what_the_user_set_since() {
        let mac = Mac(Mutex::new([("Wi-Fi".to_owned(), (true, Service::default()))].into()));
        let run = |args: &[&str]| mac.run(args);
        let mut taken = Taken::default();
        take(&run, 7890, &[], &mut taken, |_| Ok(())).unwrap();
        run(&["-setwebproxy", "Wi-Fi", "other.example", "1"]).unwrap();
        // What cannot be stored is not taken either.
        let mut other = Taken::default();
        assert!(take(&run, 7892, &[], &mut other, |_| bail!("full")).is_err());
        give_back(&run, &mut taken).unwrap();
        let now = mac.0.lock().unwrap()["Wi-Fi"].1.clone();
        assert_eq!((now.proxies[0].server.as_str(), now.proxies[0].is_on), ("other.example", true));
        assert!(!now.proxies[1].is_on && !now.proxies[2].is_on);
        drop(now);
        // One that only an earlier version noted by its port is turned off.
        run(&["-setwebproxy", "Wi-Fi", HOST, "7000"]).unwrap();
        give_back(&run, &mut Taken::read("7000").unwrap()).unwrap();
        assert!(!mac.0.lock().unwrap()["Wi-Fi"].1.proxies[0].is_on);
    }
}
