//! Whether the nodes in use answer, and what to use instead.

use crate::api::{Connection, Group, node_behind, path};
use crate::delay::Quality;
use std::time::Duration;

/// Where a slow or broken connection comes from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Verdict {
    Good,
    /// Nothing answers, with a node or without.
    Offline,
    /// What lies before the node: the Wi-Fi, the router or the provider.
    Local,
    Node,
}

impl Verdict {
    pub fn name(self) -> &'static str {
        match self {
            Self::Good => "good",
            Self::Offline => "offline",
            Self::Local => "local",
            Self::Node => "node",
        }
    }
}

/// A third of the answers lost is felt on every page.
const MAX_LOST: f32 = 1.0 / 3.0;

fn is_good(quality: &Quality, max_average: u32, max_jitter: u32) -> bool {
    let is_heard = (quality.lost as f32) < quality.asked as f32 * MAX_LOST;
    is_heard && quality.average.is_some_and(|a| a <= max_average) && quality.jitter <= max_jitter
}

/// `node` is `None` when no node is in use.
pub fn verdict(local: &Quality, node: Option<&Quality>) -> Verdict {
    let node_answers = node.is_some_and(|n| n.average.is_some());
    if local.average.is_none() && !node_answers {
        return Verdict::Offline;
    }
    if !is_good(local, 150, 60) {
        return Verdict::Local;
    }
    if node.is_none_or(|n| is_good(n, 600, 200)) { Verdict::Good } else { Verdict::Node }
}

fn find<'a>(groups: &'a [Group], name: &str) -> Option<&'a Group> {
    groups.iter().find(|g| g.name == name)
}

/// Data that came so lately says that a node works, as well as a test does.
const LATELY: Duration = Duration::from_secs(15);

/// Whether a node has to be tested while nobody looks: a test wakes the network up. `failed` is what the
/// last one said, `is_busy` whether there was a new connection since, and `heard` when data last came.
pub fn needs_test(failed: bool, is_busy: bool, heard: Option<Duration>) -> bool {
    heard.is_none_or(|ago| ago > LATELY) && (failed || is_busy)
}

/// The groups on the way from `target` to its node, or none when the kernel chooses on the way: it
/// leaves a dead node by itself.
fn chosen<'a>(groups: &'a [Group], target: &'a str) -> Option<(Vec<&'a Group>, &'a str)> {
    let mut path = path(groups, target);
    let node = path.pop()?;
    let on_the_way: Vec<_> = path.iter().filter_map(|name| find(groups, name)).collect();
    on_the_way.iter().all(|g| g.selectable).then_some((on_the_way, node))
}

/// The members, nodes and `DIRECT`, that the traffic for `targets` uses by the user's choice.
pub fn in_use<'a>(groups: &'a [Group], targets: &'a [String]) -> Vec<&'a str> {
    let mut nodes: Vec<&str> = targets.iter().filter_map(|t| chosen(groups, t)).map(|(_, node)| node).collect();
    nodes.sort();
    nodes.dedup();
    nodes
}

/// The connections that stay on a node which the kernel has left since for another, with that node.
pub fn left_behind<'a>(groups: &[Group], connections: &'a [Connection]) -> Vec<(&'a str, &'a str)> {
    let is_left = |c: &&Connection| {
        let Some((node, way)) = c.chain.split_first() else { return false };
        let automatic = way.iter().filter_map(|name| find(groups, name)).find(|g| !g.selectable);
        automatic.is_some_and(|g| node_behind(groups, &g.name) != node)
    };
    connections.iter().filter(is_left).map(|c| (c.id.as_str(), c.chain[0].as_str())).collect()
}

/// Which groups to give over to which automatic one, so nothing in `targets` uses `node` any more.
/// Groups that follow one of these need no change.
pub fn rescue(groups: &[Group], targets: &[String], node: &str) -> Vec<(String, String)> {
    let automatic = |g: &Group| {
        let is_other = |a: &&Group| !a.selectable && a.members.iter().any(|m| m != node);
        g.members.iter().filter_map(|m| find(groups, m)).find(is_other).map(|a| a.name.clone())
    };
    let mut changes = vec![];
    for (path, _) in targets.iter().filter_map(|t| chosen(groups, t)).filter(|(_, n)| *n == node) {
        // The last one that can: those before it follow.
        let change = path.iter().rev().find_map(|g| Some((g.name.clone(), automatic(g)?)));
        changes.extend(change.filter(|c| !changes.contains(c)));
    }
    changes
}

/// Why a node cannot be reached, whatever the network does: its server has no address.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NoAddress {
    /// It has a name, but none that the kernel can use, which only asks for IPv4.
    OnlyOther,
    /// Its name is not known at all.
    Unknown,
}

/// The node a line of the kernel's log says that of, as
/// `open connection to a.example:443 using outbound/trojan[A / HK]: lookup hk.example: empty result`.
pub fn lacks_address(line: &str) -> Option<(&str, NoAddress)> {
    let (_, rest) = line.split_once(" using outbound/")?;
    let (kind, rest) = rest.split_once('[')?;
    let (node, why) = rest.split_once("]: lookup ")?;
    // There it is the name the program asked for.
    if kind == "direct" {
        return None;
    }
    match why.rsplit_once(": ")?.1 {
        "empty result" => Some((node, NoAddress::OnlyOther)),
        "NXDOMAIN" => Some((node, NoAddress::Unknown)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(name: &str, selectable: bool, members: &[&str]) -> Group {
        let members: Vec<String> = members.iter().map(|m| m.to_string()).collect();
        Group { name: name.into(), selectable, now: members[0].clone(), members }
    }

    #[test]
    fn tells_the_network_from_the_node() {
        let line = |average, lost, jitter| Quality { asked: 6, lost, average, jitter };
        let (good, slow, dead) = (line(Some(20), 0, 5), line(Some(900), 0, 5), line(None, 6, 0));
        assert_eq!(verdict(&good, Some(&line(Some(180), 1, 20))), Verdict::Good);
        assert_eq!(verdict(&good, None), Verdict::Good);
        assert_eq!(verdict(&good, Some(&slow)), Verdict::Node);
        assert_eq!(verdict(&good, Some(&dead)), Verdict::Node);
        // A bad network makes the node look bad too.
        assert_eq!(verdict(&slow, Some(&slow)), Verdict::Local);
        assert_eq!(verdict(&line(Some(20), 2, 5), Some(&good)), Verdict::Local);
        assert_eq!(verdict(&dead, Some(&dead)), Verdict::Offline);
    }

    #[test]
    fn changes_only_the_group_others_follow() {
        let groups = [
            group("NODE", true, &["a", "b"]),
            group("PROXY", true, &["NODE", "AUTO", "DIRECT"]),
            group("Google", true, &["PROXY", "NODE", "AUTO"]),
            group("AI", true, &["NODE", "AUTO"]),
            group("TV", true, &["AUTO", "NODE"]),
            group("Home", true, &["DIRECT", "PROXY"]),
            group("AUTO", false, &["a", "b"]),
            group("Unused", true, &["a", "AUTO"]),
        ];
        let targets = ["Google", "PROXY", "AI", "TV", "Home", "DIRECT", "REJECT"].map(String::from);
        assert_eq!(in_use(&groups, &targets), ["DIRECT", "REJECT", "a"]);
        let auto = |g: &str| (g.to_owned(), "AUTO".to_owned());
        assert_eq!(rescue(&groups, &targets, "a"), [auto("PROXY"), auto("AI")]);
        assert_eq!(rescue(&groups, &targets, "b"), []);
    }

    #[test]
    fn tests_a_node_only_when_that_tells_something() {
        let ago = |seconds| Some(Duration::from_secs(seconds));
        assert!(needs_test(false, true, None) && needs_test(false, true, ago(60)));
        assert!(!needs_test(false, true, ago(5)) && !needs_test(true, true, ago(5)));
        // Nobody misses a node that nobody uses, but one that failed is asked until it is back.
        assert!(!needs_test(false, false, None) && needs_test(true, false, None));
    }

    #[test]
    fn finds_what_the_kernel_left_behind() {
        let groups = [group("PROXY", true, &["AUTO", "a"]), group("AUTO", false, &["b", "a"])];
        let connection = |id: &str, chain: &[&str]| Connection {
            id: id.into(),
            chain: chain.iter().map(|c| c.to_string()).collect(),
            ..Connection::default()
        };
        let all = [
            connection("old", &["a", "AUTO", "PROXY"]),
            connection("new", &["b", "AUTO", "PROXY"]),
            // The user's own choice is none of this.
            connection("chosen", &["a", "PROXY"]),
            connection("direct", &["DIRECT"]),
        ];
        assert_eq!(left_behind(&groups, &all), [("old", "a")]);
    }

    #[test]
    fn has_nothing_to_offer_without_another_node() {
        let groups = [group("P", true, &["a", "AUTO"]), group("AUTO", false, &["a"])];
        assert_eq!(rescue(&groups, &["P".into()], "a"), []);
    }

    #[test]
    fn knows_a_node_without_an_address() {
        let line = |kind: &str, why: &str| {
            format!(
                "[1 2ms] connection: open connection to a.example:443 using outbound/{kind}: lookup b.example: {why}"
            )
        };
        let of = |line: String| lacks_address(&line).map(|(node, why)| (node.to_owned(), why));
        let node = "A / [HK] 01".to_owned();
        assert_eq!(of(line("trojan[A / [HK] 01]", "empty result")), Some((node.clone(), NoAddress::OnlyOther)));
        assert_eq!(of(line("vless[A / [HK] 01]", "NXDOMAIN")), Some((node, NoAddress::Unknown)));
        assert_eq!(of(line("direct[DIRECT]", "NXDOMAIN")), None);
        assert_eq!(of(line("trojan[A]", "context deadline exceeded")), None);
    }
}
