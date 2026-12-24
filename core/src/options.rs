//! The parts of the template the settings page changes: DNS, sniffing and the TUN.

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
    pub strict_route: bool,
    pub exclude: Vec<String>,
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
            strict_route: t["strict_route"] == true,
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
    let rules = template["route"]["rules"].as_array_mut().context("模板缺少 route.rules")?;
    if options.sniff && !sniffs {
        rules.insert(0, json!({ "action": "sniff" }));
    } else if !options.sniff {
        rules.retain(|r| r["action"] != "sniff");
    }

    let tun = template["inbounds"].as_array_mut().into_iter().flatten().find(|i| i["type"] == "tun");
    if let (Some(tun), Some(wanted)) = (tun, &options.tun) {
        if !matches!(wanted.stack.as_str(), "system" | "gvisor" | "mixed") {
            bail!("不支持的 TUN 协议栈：{}", wanted.stack);
        }
        if !(576..=65535).contains(&wanted.mtu) {
            bail!("MTU 应在 576 到 65535 之间");
        }
        tun["stack"] = json!(wanted.stack);
        tun["mtu"] = json!(wanted.mtu);
        tun["strict_route"] = json!(wanted.strict_route);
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
    if tag.is_string() { Ok(tag) } else { bail!("模板缺少 route.default_domain_resolver") }
}

fn find_server<'a>(template: &'a Value, tag: &Value) -> Result<&'a Value> {
    let servers = template["dns"]["servers"].as_array().context("模板缺少 dns.servers")?;
    servers.iter().find(|s| tag.is_string() && s["tag"] == *tag).context("模板缺少 DNS 服务器")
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
    let text = if address.contains("://") { address.trim().to_owned() } else { format!("udp://{}", address.trim()) };
    let url = Url::parse(&text).with_context(|| format!("DNS 地址格式错误：{address}"))?;
    let kind = url.scheme();
    if !matches!(kind, "udp" | "tcp" | "tls" | "https" | "quic" | "h3") {
        bail!("不支持的 DNS 类型：{kind}");
    }
    // A name would itself have to be resolved first.
    let host: IpAddr = url
        .host_str()
        .and_then(|h| h.trim_matches(['[', ']']).parse().ok())
        .with_context(|| format!("DNS 地址要用 IP，例如 https://223.5.5.5/dns-query：{address}"))?;
    let servers = template["dns"]["servers"].as_array_mut().context("模板缺少 dns.servers")?;
    let server = servers.iter_mut().find(|s| s["tag"] == *tag).context("模板缺少 DNS 服务器")?;
    let fields = server.as_object_mut().context("DNS 服务器格式错误")?;
    fields.insert("type".into(), json!(kind));
    fields.insert("server".into(), json!(host.to_string()));
    set_or_remove(fields, "server_port", url.port().map(Value::from));
    let path = Some(url.path()).filter(|p| matches!(kind, "https" | "h3") && !matches!(*p, "" | "/" | "/dns-query"));
    set_or_remove(fields, "path", path.map(Value::from));
    Ok(())
}

fn set_or_remove(fields: &mut Map<String, Value>, key: &str, value: Option<Value>) {
    match value {
        Some(value) => drop(fields.insert(key.into(), value)),
        None => drop(fields.shift_remove(key)),
    }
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
    let dns = template["dns"].as_object_mut().context("模板缺少 dns")?;
    let rules = dns.entry("rules").or_insert_with(|| json!([])).as_array_mut().context("模板的 dns.rules 格式错误")?;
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
