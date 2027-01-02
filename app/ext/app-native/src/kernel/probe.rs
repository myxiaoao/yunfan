//! Tests of the nodes in use. The kernel knows a node by its place in the config there, so what comes of a
//! test says nothing once another config is in use.

use super::*;
use core_lib::health::NoAddress;
use core_lib::services::{self, Found};
use core_lib::speed;

/// The nodes of the config in use as this was made, by their names. No test gives a result after that one is
/// replaced: it could be that of another node.
pub struct Probe {
    /// The kernel it asks. Another one has the same nodes, and what this one does not answer any more says nothing of
    /// them.
    id: u64,
    entry: TestEntry,
    nodes: Nodes,
}

pub fn probe() -> anyhow::Result<Probe> {
    let running = kernel().as_ref().map(|r| (r.id, r.test.clone()));
    let (id, entry) = running.context(tr!("内核未运行", "The kernel is not running"))?;
    Ok(Probe { id, entry, nodes: active().nodes.clone() })
}

impl Probe {
    pub fn nodes(&self) -> &[String] {
        &self.nodes
    }

    pub fn has(&self, node: &str) -> bool {
        self.place(node).is_some()
    }

    /// Whether that config is still in use.
    pub fn is_current(&self) -> bool {
        CHANGING.load(Ordering::Relaxed) == 0 && active().nodes == self.nodes && runs(self.id)
    }

    /// Measures the delays of the nodes `is_wanted` picks, many at a time. Notes each and reports it.
    pub fn delays(
        &self,
        dir: &Path,
        is_wanted: impl Fn(&str) -> bool,
        done: impl Fn(&str, Option<u32>) + Sync,
    ) -> anyhow::Result<()> {
        let connects = crate::settings::load(dir)?.delay_connects;
        let test = delay::Test { url: options::read_test(&load_template(dir)?).url, connects };
        let wanted: Vec<usize> = (0..self.nodes.len()).filter(|i| is_wanted(&self.nodes[*i])).collect();
        delay::measure_all(&self.entry, &test, &wanted, |i, delay| {
            if self.is_current() {
                note_delay(&self.nodes[i], delay);
                done(&self.nodes[i], delay);
            }
        });
        Ok(())
    }

    /// Whether the network works without any node.
    pub fn is_online(&self) -> bool {
        delay::is_online(&self.entry, self.direct())
    }

    /// How the network does through a node; `None` for one that is not there.
    pub fn quality(&self, dir: &Path, node: &str) -> anyhow::Result<Option<Quality>> {
        let url = options::read_test(&load_template(dir)?).url;
        self.sure(self.place(node).map(|place| delay::quality(&self.entry, place, &url)))
    }

    /// The same without a node.
    pub fn direct_quality(&self) -> anyhow::Result<Quality> {
        self.sure(delay::direct_quality(&self.entry, self.direct()))
    }

    /// Milliseconds until `host` answers directly and through a node.
    pub fn first_answers(&self, node: &str, host: &str) -> anyhow::Result<(Option<u32>, Option<u32>)> {
        let place = self.place(node).context(tr!("没有这个节点", "No such node"))?;
        self.sure(std::thread::scope(|scope| {
            let direct = scope.spawn(|| delay::first_answer(&self.entry, self.direct(), host));
            let through = delay::first_answer(&self.entry, place, host);
            (direct.join().ok().flatten(), through)
        }))
    }

    /// The region of Tailscale's relays that answers first through the node a group uses now, or a node itself; `None`
    /// when none does.
    pub fn nearest_relay(&self, target: &str) -> anyhow::Result<Option<u32>> {
        let groups = api()?.groups()?;
        let node = core_lib::api::node_behind(&groups, target);
        // What is no node leads out directly.
        let place = self.place(node).unwrap_or(self.direct());
        self.sure(core_lib::derp::nearest(&self.entry, place))
    }

    /// Bytes a second through a node; `None` when it does not get there.
    pub fn speed(&self, node: &str) -> anyhow::Result<Option<u64>> {
        self.sure(self.place(node).and_then(|place| speed::measure(&self.entry, place)))
    }

    /// Looks where each node comes out, some at a time, and reports it.
    pub fn exits(&self, done: impl Fn(&str, Found) + Sync) {
        let all: Vec<usize> = (0..self.nodes.len()).collect();
        services::look_all(&self.entry, &all, |i, found| {
            if self.is_current() {
                done(&self.nodes[i], found);
            }
        });
    }

    fn place(&self, node: &str) -> Option<usize> {
        self.nodes.iter().position(|n| n == node)
    }

    /// The direct way comes after the nodes in the config.
    fn direct(&self) -> usize {
        self.nodes.len()
    }

    fn sure<T>(&self, result: T) -> anyhow::Result<T> {
        if !self.is_current() {
            bail!(tr!("配置刚刚改过，请再试一次", "The config has just changed. Try again"));
        }
        Ok(result)
    }

    /// One of a config that had other nodes with the same names.
    #[cfg(test)]
    pub(super) fn outdated(self) -> Self {
        Self { nodes: Nodes { print: 0, ..self.nodes }, ..self }
    }
}

/// The nodes whose server has no address, until they answer.
static NO_ADDRESS: Mutex<Vec<(String, NoAddress)>> = Mutex::new(vec![]);

pub(super) fn note_no_address(line: &str) {
    let Some((node, why)) = health::lacks_address(line) else { return };
    let mut all = lock(&NO_ADDRESS);
    all.retain(|(known, _)| known != node);
    all.push((node.to_owned(), why));
}

/// Nodes of the same names can have other servers now.
pub(super) fn forget_no_address() {
    lock(&NO_ADDRESS).clear();
}

pub fn no_address(node: &str) -> Option<NoAddress> {
    lock(&NO_ADDRESS).iter().find(|(known, _)| known == node).map(|(_, why)| *why)
}

fn note_delay(node: &str, delay: Option<u32>) {
    lock(&DELAYS).insert(node.to_owned(), delay);
    let mut history = lock(&HISTORY);
    let history = history.entry(node.to_owned()).or_default();
    history.push_back(delay.unwrap_or(0));
    while history.len() > MAX_HISTORY {
        history.pop_front();
    }
    if delay.is_some() {
        lock(&NO_ADDRESS).retain(|(known, _)| known != node);
        note_answer(node);
    }
}
