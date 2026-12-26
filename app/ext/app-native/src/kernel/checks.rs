//! What the user asks of the network: where a site goes, and whether it, a node or a port can be used.

use super::*;

/// Adds to the kernel's words about a port in use which program has it.
pub(super) fn name_holder(error: anyhow::Error) -> anyhow::Error {
    let text = error.to_string();
    let place = text.split_once(": bind: address already in use").map(|(before, _)| before);
    let port = place.and_then(|p| p.rsplit(':').next()?.parse().ok());
    match port.and_then(holder_of) {
        Some(name) => anyhow::anyhow!(tr!("{text}（占用端口的是 {name}）", "{text} (the port is used by {name})")),
        None => error,
    }
}

/// How the network does without a node, and through `node` when that is one.
pub fn check_network(dir: &Path, node: &str) -> anyhow::Result<(Quality, Option<Quality>)> {
    let (entry, nodes) = test_entry()?;
    // Without nodes the kernel has no entry for tests: asked there, a good network would look dead.
    if nodes.is_empty() {
        return Ok((delay::plain_quality(), None));
    }
    let index = nodes.iter().position(|n| n == node);
    let url = options::read_test(&load_template(dir)?).url;
    // The direct way comes after the nodes in the config.
    let local = delay::direct_quality(&entry, nodes.len());
    Ok((local, index.map(|index| delay::quality(&entry, index, &url))))
}

/// The rule an address meets, and the way from its target to a node.
pub fn lookup(dir: &Path, text: &str) -> anyhow::Result<(String, Vec<String>)> {
    let api = api()?;
    let config = serde_json::from_slice(&std::fs::read(dir.join(CONFIG_FILE))?)?;
    let slots = active().slots.clone();
    let found = lookup::find(&api, &config, &slots, port(dir)?, text)?;
    let groups = api.groups()?;
    let way = path(&groups, &found.target).into_iter().map(str::to_owned).collect();
    Ok((found.condition, way))
}

/// The node in use for an address, or in general when that goes directly, and how long the address takes
/// to answer directly and through the node.
pub fn compare(dir: &Path, address: &str) -> anyhow::Result<(String, Option<u32>, Option<u32>)> {
    let host = rules::domain(address.trim());
    if host.is_empty() || host.contains(char::is_whitespace) {
        bail!(tr!("请填写网址或域名", "Enter a URL or a domain"));
    }
    let (entry, nodes) = test_entry()?;
    let groups = api()?.groups()?;
    let (_, way) = lookup(dir, host)?;
    let index = |node: &str| nodes.iter().position(|n| n == node);
    let general = main_way("global");
    let node = way.last().and_then(|n| index(n)).or_else(|| index(node_behind(&groups, &general)));
    let node = node.context(tr!("没有可以比较的节点", "There is no node to compare with"))?;
    // The direct way comes after the nodes in the config.
    let (direct, through) = std::thread::scope(|scope| {
        let direct = scope.spawn(|| delay::first_answer(&entry, nodes.len(), host));
        let through = delay::first_answer(&entry, node, host);
        (direct.join().ok().flatten(), through)
    });
    Ok((nodes[node].clone(), direct, through))
}

/// Where the rules send a site, how long its first answer takes, or what kept it from coming.
pub struct Visited {
    pub condition: String,
    pub way: Vec<String>,
    pub answer: Result<u32, (Problem, String)>,
}

/// Opens a site as programs do that use the proxy's port.
pub fn visit(dir: &Path, address: &str) -> anyhow::Result<Visited> {
    let host = rules::domain(address.trim());
    api()?;
    // Without an address for its name no rule may take it, which the visit then says too.
    let (condition, way) = lookup(dir, host).unwrap_or_default();
    let start = core_lib::journal::now();
    let answer = visit::visit(port(dir)?, host).map_err(|(problem, reason)| {
        // The kernel knows more of it than whoever asked. Its lines come in the order of their dates.
        let last = |words: &str| core_lib::log::search(dir, &Search::new(words), 1).unwrap_or_default().pop();
        let said = last(&format!("inbound connection to {host}:443")).and_then(|l| last(&format!("error [{}", l.id)));
        let said = said.filter(|l| format!("{} {}", l.date, l.time).as_str() >= start.get(6..).unwrap_or_default());
        match said {
            Some(line) => (Problem::of(&line.message), line.message),
            None => (problem, reason),
        }
    });
    Ok(Visited { condition, way, answer })
}

/// Refuses a port the kernel could not take, before it ends over it.
pub fn check_port(dir: &Path, wanted: u16) -> anyhow::Result<()> {
    let template = load_template(dir)?;
    let is_own = options::port(&template) == Some(wanted) || ports::list(&template).iter().any(|p| p.port == wanted);
    if !is_own && TcpListener::bind(("127.0.0.1", wanted)).is_err() {
        bail!(tr!(
            "端口 {wanted} 已被 {} 占用",
            "Port {wanted} is used by {}",
            holder_of(wanted).unwrap_or_else(|| tr!("其他软件", "another app"))
        ));
    }
    Ok(())
}
