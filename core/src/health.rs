//! Whether the nodes in use answer, and what to use instead.

use crate::api::{Group, path};

fn find<'a>(groups: &'a [Group], name: &str) -> Option<&'a Group> {
    groups.iter().find(|g| g.name == name)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn group(name: &str, selectable: bool, members: &[&str]) -> Group {
        let members: Vec<String> = members.iter().map(|m| m.to_string()).collect();
        Group { name: name.into(), selectable, now: members[0].clone(), members }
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
    fn has_nothing_to_offer_without_another_node() {
        let groups = [group("P", true, &["a", "AUTO"]), group("AUTO", false, &["a"])];
        assert_eq!(rescue(&groups, &["P".into()], "a"), []);
    }
}
