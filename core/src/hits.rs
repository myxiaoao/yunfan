//! How often each rule is met. The kernel's live log names the rule of every connection, those it
//! refuses too, which its list of connections does not have.

use crate::destination::Destination;
use crate::subscription::{now, write_private};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

const FILE: &str = "rule-hits.json";
/// Connections whose rule is not known yet. More than these are some whose end was never told.
const MAX_OPEN: usize = 2000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Hits {
    /// Unix seconds of the first count.
    pub since: u64,
    /// By what a rule matches, so it keeps its count in another place.
    rules: HashMap<String, Hit>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Hit {
    pub count: u64,
    /// Unix seconds.
    pub last: u64,
}

impl Hits {
    /// Nothing counted yet, from now on.
    pub fn start() -> Self {
        Self { since: now(), rules: HashMap::new() }
    }

    pub fn load(dir: &Path) -> Self {
        let stored = fs::read(dir.join(FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok());
        stored.unwrap_or_else(Self::start)
    }

    pub fn save(&self, dir: &Path) -> Result<()> {
        write_private(&dir.join(FILE), &serde_json::to_vec(self)?)
    }

    pub fn count(&mut self, condition: String) {
        let hit = self.rules.entry(condition).or_default();
        *hit = Hit { count: hit.count + 1, last: now() };
    }

    pub fn of(&self, condition: &str) -> Hit {
        self.rules.get(condition).copied().unwrap_or_default()
    }
}

/// Follows the lines of the log.
#[derive(Default)]
pub struct Follower {
    open: HashMap<String, Destination>,
}

impl Follower {
    /// The index of the rule a connection met, with where the connection goes, once a line tells.
    pub fn read(&mut self, line: &str) -> Option<(usize, Destination)> {
        let id = line.strip_prefix('[')?.split([' ', ']']).next()?;
        if let Some(index) = met(line) {
            // Later lines are of no more use.
            return Some((index, self.open.remove(id).unwrap_or_default()));
        }
        if line.contains("] outbound/") {
            self.open.remove(id);
        } else if self.open.contains_key(id) || line.contains("inbound ") || line.contains("found process path") {
            if self.open.len() >= MAX_OPEN {
                self.open.clear();
            }
            self.open.entry(id.to_owned()).or_default().learn(line);
        }
        None
    }
}

/// The index in `router: match[4] rule_set=cn => route(DIRECT)`. A first look, `pre-match`, counts
/// only when it refuses: the others are looked at again. The rules for DNS have lines like it.
pub(crate) fn met(line: &str) -> Option<usize> {
    let (before, rest) = line.split_once("router: ")?.1.split_once("match[")?;
    let (index, rest) = rest.split_once(']')?;
    let action = rest.rsplit_once("=> ")?.1;
    let is_last = action.starts_with("reject") || (action.starts_with("route(") && !before.ends_with("pre-"));
    is_last.then(|| index.parse().ok())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_connections_that_mix() {
        let mut follower = Follower::default();
        let mut read = |line: &str| follower.read(line).map(|(i, to)| (i, to.host, to.port));
        assert_eq!(read("[1 0ms] inbound/tun[tun]: inbound connection to a.example:443"), None);
        assert_eq!(read("[2 0ms] inbound/tun[tun]: inbound connection to b.example:80"), None);
        assert_eq!(read("[1 0ms] router: match[0] => sniff"), None);
        assert_eq!(read("[1 0ms] router: pre-match[5] domain=x => route(DIRECT)"), None);
        assert_eq!(read("[1 0ms] dns: match[3] rule_set=x => route(cn)"), None);
        assert_eq!(read("[2 1ms] router: match[7] rule_set=x => reject(drop)"), Some((7, "b.example".into(), 80)));
        assert_eq!(read("[1 1ms] router: match[5] domain=x => route(DIRECT)"), Some((5, "a.example".into(), 443)));
        assert_eq!(read("[3 0ms] router: pre-match[2] port=3478 => reject"), Some((2, String::new(), 0)));
        assert_eq!(read("no connection"), None);
        assert!(follower.open.is_empty());
    }

    #[test]
    fn keeps_counts_over_restarts() {
        let dir = tempfile::tempdir().unwrap();
        let mut hits = Hits::load(dir.path());
        assert!(hits.since > 0);
        hits.count("a".into());
        hits.count("a".into());
        hits.save(dir.path()).unwrap();
        let hits = Hits::load(dir.path());
        assert_eq!((hits.of("a").count, hits.of("b")), (2, Hit::default()));
        assert!(hits.of("a").last >= hits.since);
    }
}
