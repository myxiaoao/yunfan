//! The parts of the template the settings page changes: the port, DNS, sniffing, the TUN and delay tests.

use crate::delay;
use crate::ports;
use crate::tr;
use anyhow::{Context, Result, bail};
use serde_json::{Map, Value, json};
use std::net::IpAddr;
use url::Url;

#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    /// Resolves what goes out directly, and the nodes themselves.
    pub direct_dns: String,
    /// Resolves the rest; `None` when the template has no such server.
    pub proxy_dns: Option<String>,
    /// Domains that get real addresses: `a.example`, `+.a.example` with its subdomains, `*` for any text.
    pub real_ip: Vec<String>,
    pub sniff: bool,
    pub tun: Option<Tun>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tun {
    pub stack: String,
    pub mtu: u32,
    pub exclude: Vec<String>,
}

/// How the delay of nodes is tested. The automatic groups share it.
#[derive(Debug, Clone, PartialEq)]
pub struct Test {
    pub url: String,
    /// Seconds between the tests of the automatic groups.
    pub interval: u64,
    /// Milliseconds another node must be faster by before an automatic group changes to it.
    pub tolerance: u64,
}

/// The port programs connect to, from the `mixed` inbound.
pub fn port(template: &Value) -> Option<u16> {
    let mixed = template["inbounds"].as_array()?.iter().find(|i| i["type"] == "mixed")?;
    mixed["listen_port"].as_u64()?.try_into().ok()
}

pub fn set_port(template: &mut Value, port: u16) -> Result<()> {
    check_port(port)?;
    if ports::list(template).iter().any(|p| p.port == port) {
        bail!(tr!("端口 {port} 已经有固定的线路", "Port {port} already has a fixed route"));
    }
    let inbounds = template["inbounds"].as_array_mut().into_iter().flatten();
    let mixed = inbounds
        .into_iter()
        .find(|i| i["type"] == "mixed")
        .context(tr!("模板中没有 mixed 入站", "The template has no mixed inbound"))?;
    mixed["listen_port"] = json!(port);
    Ok(())
}

pub(crate) fn check_port(port: u16) -> Result<()> {
    // The system keeps those below for its own services.
    if port < 1024 {
        bail!(tr!("端口应在 1024 到 65535 之间", "The port must be between 1024 and 65535"));
    }
    Ok(())
}

pub fn read_test(template: &Value) -> Test {
    let group = template["outbounds"].as_array().into_iter().flatten().find(|o| o["type"] == "urltest");
    let field = |key: &str| group.and_then(|g| g.get(key));
    Test {
        url: field("url").and_then(Value::as_str).unwrap_or(delay::URL).to_owned(),
        // The kernel's own defaults.
        interval: field("interval").and_then(Value::as_str).and_then(seconds).unwrap_or(180),
        tolerance: field("tolerance").and_then(Value::as_u64).unwrap_or(50),
    }
}

pub fn write_test(template: &mut Value, test: &Test) -> Result<()> {
    let url = test.url.trim();
    if !matches!(Url::parse(url).as_ref().map(Url::scheme), Ok("http" | "https")) {
        bail!(tr!("测速网址应以 http:// 或 https:// 开头", "The test URL must start with http:// or https://"));
    }
    // The kernel stops testing a group nobody uses for 30 minutes, and refuses a longer interval.
    if !(30..=1800).contains(&test.interval) {
        bail!(tr!("测速间隔应在 30 到 1800 秒之间", "The test interval must be between 30 and 1800 seconds"));
    }
    if test.tolerance > 5000 {
        bail!(tr!(
            "切换容差应在 0 到 5000 毫秒之间",
            "The switching tolerance must be between 0 and 5000 milliseconds"
        ));
    }
    let outbounds = template["outbounds"].as_array_mut().into_iter().flatten();
    for group in outbounds.filter(|o| o["type"] == "urltest") {
        group["url"] = json!(url);
        group["interval"] = json!(format!("{}s", test.interval));
        group["tolerance"] = json!(test.tolerance);
    }
    Ok(())
}

/// `300s`, `5m` or `1h30m` as the kernel writes a time.
fn seconds(text: &str) -> Option<u64> {
    let (mut total, mut number) = (0, String::new());
    for c in text.chars() {
        let unit = match c {
            '0'..='9' => {
                number.push(c);
                continue;
            }
            's' => 1,
            'm' => 60,
            'h' => 3600,
            _ => return None,
        };
        total += number.parse::<u64>().ok()? * unit;
        number.clear();
    }
    number.is_empty().then_some(total).filter(|t| *t > 0)
}

pub fn read(template: &Value) -> Result<Options> {
    let tun = template["inbounds"].as_array().into_iter().flatten().find(|i| i["type"] == "tun");
    let proxy_tag = &template["dns"]["final"];
    Ok(Options {
        direct_dns: address(find_server(template, direct_tag(template)?)?),
        proxy_dns: find_server(template, proxy_tag).ok().map(address),
        real_ip: real_ip_rule(template).map(|i| patterns(&template["dns"]["rules"][i])).unwrap_or_default(),
        sniff: rules(template).iter().any(|r| r["action"] == "sniff"),
        tun: tun.map(|t| Tun {
            stack: t["stack"].as_str().unwrap_or("mixed").into(),
            mtu: t["mtu"].as_u64().unwrap_or(9000) as u32,
            exclude: strings(&t["route_exclude_address"]),
        }),
    })
}

pub fn write(template: &mut Value, options: &Options) -> Result<()> {
    let direct = direct_tag(template)?.clone();
    set_server(template, &direct, &options.direct_dns)?;
    if let Some(proxy) = &options.proxy_dns {
        let tag = template["dns"]["final"].clone();
        set_server(template, &tag, proxy)?;
    }
    set_real_ip(template, &direct, &options.real_ip)?;

    let sniffs = rules(template).iter().any(|r| r["action"] == "sniff");
    let rules = template["route"]["rules"]
        .as_array_mut()
        .context(tr!("模板缺少 route.rules", "The template has no route.rules"))?;
    if options.sniff && !sniffs {
        rules.insert(0, json!({ "action": "sniff" }));
    } else if !options.sniff {
        rules.retain(|r| r["action"] != "sniff");
    }

    let tun = template["inbounds"].as_array_mut().into_iter().flatten().find(|i| i["type"] == "tun");
    if let (Some(tun), Some(wanted)) = (tun, &options.tun) {
        if !matches!(wanted.stack.as_str(), "system" | "gvisor" | "mixed") {
            bail!(tr!("不支持的 TUN 协议栈：{}", "Unsupported TUN stack: {}", wanted.stack));
        }
        if !(576..=65535).contains(&wanted.mtu) {
            bail!(tr!("MTU 应在 576 到 65535 之间", "The MTU must be between 576 and 65535"));
        }
        tun["stack"] = json!(wanted.stack);
        tun["mtu"] = json!(wanted.mtu);
        tun["route_exclude_address"] = json!(clean(&wanted.exclude));
    }
    Ok(())
}

fn rules(template: &Value) -> &[Value] {
    template["route"]["rules"].as_array().map(Vec::as_slice).unwrap_or_default()
}

fn direct_tag(template: &Value) -> Result<&Value> {
    let resolver = &template["route"]["default_domain_resolver"];
    let tag = if resolver.is_object() { &resolver["server"] } else { resolver };
    if tag.is_string() {
        Ok(tag)
    } else {
        bail!(tr!("模板缺少 route.default_domain_resolver", "The template has no route.default_domain_resolver"))
    }
}

fn find_server<'a>(template: &'a Value, tag: &Value) -> Result<&'a Value> {
    let servers = template["dns"]["servers"]
        .as_array()
        .context(tr!("模板缺少 dns.servers", "The template has no dns.servers"))?;
    servers
        .iter()
        .find(|s| tag.is_string() && s["tag"] == *tag)
        .context(tr!("模板缺少 DNS 服务器", "The template has no DNS server"))
}

/// `https://223.5.5.5/dns-query`, `tls://1.1.1.1`, or the address alone for plain UDP.
fn address(server: &Value) -> String {
    let host = server["server"].as_str().unwrap_or_default();
    let host = if host.contains(':') { format!("[{host}]") } else { host.to_owned() };
    let port = server["server_port"].as_u64().map(|p| format!(":{p}")).unwrap_or_default();
    match server["type"].as_str().unwrap_or("udp") {
        "udp" => format!("{host}{port}"),
        kind @ ("https" | "h3") => format!("{kind}://{host}{port}{}", server["path"].as_str().unwrap_or("/dns-query")),
        kind => format!("{kind}://{host}{port}"),
    }
}

fn set_server(template: &mut Value, tag: &Value, address: &str) -> Result<()> {
    if self::address(find_server(template, tag)?) == address.trim() {
        return Ok(());
    }
    let servers = template["dns"]["servers"]
        .as_array_mut()
        .context(tr!("模板缺少 dns.servers", "The template has no dns.servers"))?;
    let server = servers
        .iter_mut()
        .find(|s| s["tag"] == *tag)
        .context(tr!("模板缺少 DNS 服务器", "The template has no DNS server"))?;
    let fields = server.as_object_mut().context(tr!("DNS 服务器格式错误", "The DNS server is damaged"))?;
    let new = self::server(address)?;
    for key in ["type", "server", "server_port", "path"] {
        match new.get(key) {
            Some(value) => drop(fields.insert(key.into(), value.clone())),
            None => drop(fields.shift_remove(key)),
        }
    }
    Ok(())
}

/// The kernel's words for a server at an address as [`address`] gives it.
pub(crate) fn server(address: &str) -> Result<Map<String, Value>> {
    let text = if address.contains("://") { address.trim().to_owned() } else { format!("udp://{}", address.trim()) };
    let url =
        Url::parse(&text).with_context(|| tr!("DNS 地址格式错误：{address}", "Malformed DNS address: {address}"))?;
    let kind = url.scheme();
    if !matches!(kind, "udp" | "tcp" | "tls" | "https" | "quic" | "h3") {
        bail!(tr!("不支持的 DNS 类型：{kind}", "Unsupported kind of DNS: {kind}"));
    }
    // A name would itself have to be resolved first.
    let host: IpAddr = url.host_str().and_then(|h| h.trim_matches(['[', ']']).parse().ok()).with_context(|| {
        tr!(
            "DNS 地址要用 IP，例如 https://223.5.5.5/dns-query：{address}",
            "A DNS address needs an IP, such as https://223.5.5.5/dns-query: {address}"
        )
    })?;
    let mut fields = Map::new();
    fields.insert("type".into(), json!(kind));
    fields.insert("server".into(), json!(host.to_string()));
    if let Some(port) = url.port() {
        fields.insert("server_port".into(), json!(port));
    }
    let path = url.path();
    if matches!(kind, "https" | "h3") && !matches!(path, "" | "/" | "/dns-query") {
        fields.insert("path".into(), json!(path));
    }
    Ok(fields)
}

/// The DNS rule that sends listed domains to the direct server.
fn real_ip_rule(template: &Value) -> Option<usize> {
    let direct = direct_tag(template).ok()?;
    let rules = template["dns"]["rules"].as_array()?;
    let lists = |r: &Value| ["domain", "domain_suffix", "domain_regex"].iter().any(|k| r.get(k).is_some());
    rules.iter().position(|r| r["server"] == *direct && lists(r))
}

fn set_real_ip(template: &mut Value, direct: &Value, wanted: &[String]) -> Result<()> {
    let at = real_ip_rule(template);
    let dns = template["dns"].as_object_mut().context(tr!("模板缺少 dns", "The template has no dns"))?;
    let rules = dns
        .entry("rules")
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .context(tr!("模板的 dns.rules 格式错误", "The dns.rules of the template is damaged"))?;
    let mut rule = Map::new();
    let mut add = |key: &str, value: String| {
        let list = rule.entry(key).or_insert_with(|| json!([]));
        list.as_array_mut().expect("just made").push(json!(value));
    };
    for pattern in clean(wanted) {
        if let Some(suffix) = pattern.strip_prefix("+.") {
            add("domain_suffix", suffix.to_owned());
        } else if pattern.contains('*') {
            add("domain_regex", format!("^{}$", pattern.replace('.', r"\.").replace('*', ".*")));
        } else {
            add("domain", pattern);
        }
    }
    let at = match at {
        Some(at) => {
            rules.remove(at);
            at
        }
        // Before the rules that answer everything else.
        None => rules.iter().position(|r| r.get("query_type").is_some()).unwrap_or(rules.len()),
    };
    if !rule.is_empty() {
        rule.insert("server".into(), direct.clone());
        rules.insert(at, Value::Object(rule));
    }
    Ok(())
}

fn patterns(rule: &Value) -> Vec<String> {
    let mut all = strings(&rule["domain"]);
    all.extend(strings(&rule["domain_suffix"]).iter().map(|s| format!("+.{s}")));
    all.extend(strings(&rule["domain_regex"]).iter().map(|r| {
        let inner = r.trim_start_matches('^').trim_end_matches('$');
        inner.replace(".*", "*").replace(r"\.", ".")
    }));
    all
}

fn strings(value: &Value) -> Vec<String> {
    value.as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_owned)).collect()
}

fn clean(lines: &[String]) -> Vec<String> {
    lines.iter().map(|l| l.trim().to_owned()).filter(|l| !l.is_empty()).collect()
}
