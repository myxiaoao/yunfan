//! How the nodes do: their tests, those that fail or are gone, and what groups use instead.

use super::*;

/// The nodes the user chose that are gone.
pub(super) static LOST: Mutex<Vec<Lost>> = Mutex::new(vec![]);

/// The last delay of each tested node; `None` for one that did not answer.
pub(super) static DELAYS: LazyLock<Mutex<HashMap<String, Option<u32>>>> = LazyLock::new(Mutex::default);

/// What the last tests of each node gave, oldest first; 0 when it did not answer.
pub(super) static HISTORY: LazyLock<Mutex<HashMap<String, VecDeque<u32>>>> = LazyLock::new(Mutex::default);
pub(super) const MAX_HISTORY: usize = 12;

/// When data last came from each node.
pub(super) static HEARD: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Mutex::default);
/// Whether there was a new connection since the last look at the nodes in use.
pub(super) static BUSY: AtomicBool = AtomicBool::new(true);
/// The nodes that did not answer in that look.
pub(super) static SILENT: Mutex<Vec<String>> = Mutex::new(vec![]);
/// Those the log says have failed, with since when, until a test has an answer again.
pub(super) static DOWN: LazyLock<Mutex<HashMap<String, SystemTime>>> = LazyLock::new(Mutex::default);

/// The last tests of the nodes that are in use now, by their tags.
pub fn history() -> Vec<(String, Vec<u32>)> {
    let nodes = active().nodes.clone();
    let mut history = lock(&HISTORY);
    history.retain(|node, _| nodes.iter().any(|n| n == node));
    history.iter().map(|(node, all)| (node.clone(), all.iter().copied().collect())).collect()
}

/// Tests the nodes behind the members of a group, or every node. Results show as they come. A group
/// that goes by speed chooses anew.
pub fn test(dir: &Path, group: Option<&str>) -> anyhow::Result<()> {
    test_delays(dir, group)?;
    if group.is_some_and(is_by_speed) {
        speed::ask();
    }
    Ok(())
}

pub fn test_delays(dir: &Path, group: Option<&str>) -> anyhow::Result<()> {
    let (entry, nodes) = test_entry()?;
    let wanted: Vec<usize> = match group {
        None => (0..nodes.len()).collect(),
        Some(name) => {
            let groups = api()?.groups()?;
            let group =
                groups.iter().find(|g| g.name == name).context(tr!("没有这个策略组", "No such policy group"))?;
            let behind: Vec<&str> = group.members.iter().map(|m| node_behind(&groups, m)).collect();
            (0..nodes.len()).filter(|i| behind.contains(&nodes[*i].as_str())).collect()
        }
    };
    let url = options::read_test(&load_template(dir)?).url;
    delay::measure_all(&entry, &url, &wanted, |i, delay| note_delay(&nodes, i, delay));
    Ok(())
}

pub(super) fn note_delay(nodes: &Nodes, index: usize, delay: Option<u32>) {
    if is_current(nodes) {
        lock(&DELAYS).insert(nodes[index].clone(), delay);
        let mut history = lock(&HISTORY);
        let history = history.entry(nodes[index].clone()).or_default();
        history.push_back(delay.unwrap_or(0));
        while history.len() > MAX_HISTORY {
            history.pop_front();
        }
        if delay.is_some() {
            note_answer(&nodes[index]);
        }
    }
}

/// Notes that a node missed several tests in a row.
pub fn note_failure(node: &str) {
    let mut down = lock(&DOWN);
    if !down.contains_key(node) {
        down.insert(node.to_owned(), SystemTime::now());
        journal::warn(&tr!("节点 {node} 连续几次没有响应", "Node {node} missed several tests in a row"));
    }
}

/// A node that was left is not tested until something asks for it, so it may have been back for a while.
pub(super) fn note_answer(node: &str) {
    if let Some(since) = lock(&DOWN).remove(node) {
        let minutes = since.elapsed().unwrap_or_default().as_secs().div_ceil(60);
        journal::info(&tr!(
            "节点 {node} 又有响应了，距发现故障约 {minutes} 分钟",
            "Node {node} answers again, about {minutes} min after the failure was noticed"
        ));
    }
}

/// Tests the nodes the rules lead to by the user's choice. Gives those that do not answer, or
/// `None` when that says nothing because the network itself is down. Closes what is left on a dead node
/// that an automatic group used before. Unless the user sees the delays, only nodes in doubt are tested.
pub fn failing_nodes(dir: &Path, is_seen: bool) -> anyhow::Result<Option<Vec<String>>> {
    let (entry, nodes) = test_entry()?;
    let (groups, targets) = (api()?.groups()?, targets(dir)?);
    let used = health::in_use(&groups, &targets);
    let connections = kernel().as_ref().and_then(|r| Some(r.monitor.as_ref()?.connections().to_vec()));
    let connections = connections.unwrap_or_default();
    let left = health::left_behind(&groups, &connections);
    let is_busy = BUSY.swap(false, Ordering::Relaxed);
    let (heard, silent) = (lock(&HEARD).clone(), lock(&SILENT).clone());
    let in_doubt = |node: &str| {
        let ago = heard.get(node).map(Instant::elapsed);
        is_seen || health::needs_test(silent.iter().any(|s| s == node), is_busy, ago)
    };
    let is_wanted = |node: &str| (used.contains(&node) || left.iter().any(|(_, n)| *n == node)) && in_doubt(node);
    let wanted: Vec<usize> = (0..nodes.len()).filter(|i| is_wanted(&nodes[*i])).collect();
    let failing = Mutex::new(vec![]);
    let url = options::read_test(&load_template(dir)?).url;
    delay::measure_all(&entry, &url, &wanted, |i, delay| {
        note_delay(&nodes, i, delay);
        if delay.is_none() {
            lock(&failing).push(nodes[i].clone());
        }
    });
    // Under another config the places are those of others.
    if !is_current(&nodes) {
        return Ok(None);
    }
    let mut failing = std::mem::take(&mut *lock(&failing));
    *lock(&SILENT) = failing.clone();
    // The direct way comes after the nodes in the config.
    if !failing.is_empty() && !delay::is_online(&entry, nodes.len()) {
        return Ok(None);
    }
    let dead: Vec<_> = left.iter().filter(|(_, node)| failing.iter().any(|f| f == node)).collect();
    if !dead.is_empty() {
        journal::info(&tr!(
            "断开了留在失效节点上的 {} 个连接",
            "Closed {} connections left on a node that failed",
            dead.len()
        ));
        let api = api()?;
        // One may have ended by itself meanwhile.
        dead.iter().for_each(|(id, _)| drop(api.close(Some(id))));
    }
    failing.retain(|node| used.contains(&node.as_str()));
    Ok(Some(failing))
}

/// The automatic groups that can take over from a node.
pub fn substitutes(dir: &Path, node: &str) -> anyhow::Result<Vec<(String, String)>> {
    Ok(health::rescue(&api()?.groups()?, &targets(dir)?, node))
}

/// A node the user chose that is in no subscription any more, and what its group uses instead.
#[derive(Debug, Clone, PartialEq)]
pub struct Lost {
    pub group: String,
    pub node: String,
    pub now: String,
}

/// Those since the last time this was asked.
pub fn take_lost() -> Vec<Lost> {
    std::mem::take(&mut *lock(&LOST))
}

/// The nodes that these groups use by the user's choice, with the groups.
pub(super) fn chosen_nodes(groups: Vec<Group>) -> Vec<(String, String)> {
    let active = active();
    let is_chosen = |g: &Group| !is_by_speed(&g.name) && active.nodes.contains(&g.now);
    groups.into_iter().filter(is_chosen).map(|g| (g.name, g.now)).collect()
}

/// Notes which of these are gone. The kernel then uses the first member of the group without a word, and
/// goes back when the node is there again.
pub(super) fn note_lost(chosen: Vec<(String, String)>) {
    let active = active();
    let gone: Vec<_> = chosen.into_iter().filter(|(_, node)| !active.nodes.contains(node)).collect();
    if gone.is_empty() {
        return;
    }
    let groups = groups().unwrap_or_default();
    for (group, node) in gone {
        let Some(now) = groups.iter().find(|g| g.name == group).map(|g| g.now.clone()) else { continue };
        journal::warn(&tr!(
            "{group} 选的节点 {node} 已不在订阅里，改用 {now}",
            "{node}, chosen in {group}, is no longer in the subscription; using {now}"
        ));
        lock(&LOST).push(Lost { group, node, now });
    }
}

/// A group that was given over to an automatic one, and what it used before.
pub struct Switch {
    pub group: String,
    pub from: String,
    pub to: String,
}

/// Gives the groups that use `node` over to an automatic one.
/// One that fails is no reason to forget those before it: they are to come back.
pub fn leave(dir: &Path, node: &str) -> anyhow::Result<Vec<Switch>> {
    let (api, mut switches) = (api()?, vec![]);
    let result = leave_each(&api, substitutes(dir, node)?, node, &mut switches);
    if switches.is_empty() { result.map(|()| switches) } else { Ok(switches) }
}

pub(super) fn leave_each(
    api: &Api,
    substitutes: Vec<(String, String)>,
    node: &str,
    switches: &mut Vec<Switch>,
) -> anyhow::Result<()> {
    for (group, automatic) in substitutes {
        // Its last test may be from before the node failed.
        api.retest(&automatic)?;
        if node_behind(&api.groups()?, &automatic) == node {
            bail!(tr!("{automatic} 中没有其他可用的节点", "{automatic} has no other usable node"));
        }
        let from = api.groups()?.into_iter().find(|g| g.name == group).map(|g| g.now).unwrap_or_default();
        api.select(&group, &automatic)?;
        journal::warn(&tr!(
            "{node} 没有响应，{group} 改用 {automatic}",
            "{node} does not respond; {group} now uses {automatic}"
        ));
        switches.push(Switch { group, from, to: automatic });
    }
    Ok(())
}

/// Gives groups back what they used, but for those the user changed since.
pub fn come_back(switches: Vec<Switch>) -> anyhow::Result<()> {
    let api = api()?;
    let groups = api.groups()?;
    let is_as_left = |s: &Switch| groups.iter().any(|g| g.name == s.group && g.now == s.to);
    switches.iter().filter(|s| is_as_left(s)).try_for_each(|s| {
        journal::info(&tr!("{} 切回 {}", "{} switched back to {}", s.group, s.from));
        api.select(&s.group, &s.from)
    })
}

/// Where nodes are tested, and the nodes by their index there.
pub fn test_entry() -> anyhow::Result<(TestEntry, Nodes)> {
    let entry = kernel().as_ref().map(|r| r.test.clone()).context(tr!("内核未运行", "The kernel is not running"))?;
    Ok((entry, active().nodes.clone()))
}

/// Whether a node answers, as a delay test asks it.
pub fn answers(dir: &Path, node: &str) -> anyhow::Result<bool> {
    let (entry, nodes) = test_entry()?;
    let index = nodes.iter().position(|n| n == node).context(tr!("没有这个节点", "No such node"))?;
    let url = options::read_test(&load_template(dir)?).url;
    let does = Mutex::new(false);
    delay::measure_all(&entry, &url, &[index], |_, delay| {
        note_delay(&nodes, index, delay);
        *lock(&does) = delay.is_some();
    });
    Ok(*lock(&does))
}

/// Where the traffic goes in the mode in use: where the rules send it, or all of it one way.
pub(super) fn targets(dir: &Path) -> anyhow::Result<Vec<String>> {
    let mut template = load_template(dir)?;
    match api()?.mode()?.as_str() {
        "direct" => return Ok(vec![]),
        "global" => return Ok(rules::global(&template).into_iter().collect()),
        _ => {}
    }
    rule_groups::leave_out_paused(&mut template)?;
    Ok(rules::list(&template).into_iter().map(|r| r.target).collect())
}

/// The last delay of the node behind a member: 0 when it did not answer, `None` when not tested.
pub fn delay_of(groups: &[Group], member: &str) -> Option<u32> {
    lock(&DELAYS).get(node_behind(groups, member)).map(|d| d.unwrap_or(0))
}
