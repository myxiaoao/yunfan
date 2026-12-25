//! Which node downloads fastest. The delay alone misleads: a node can answer a small test at once and
//! still be slow for a page.

use crate::delay::{TestEntry, agent, user};
use std::time::{Duration, Instant};

/// The same amount from either, the second for where the first refuses.
const URLS: [&str; 2] = ["https://speed.cloudflare.com/__down?bytes=1048576", "http://cachefly.cachefly.net/1mb.test"];
const SIZE: u64 = 1 << 20;
const TIMEOUT: Duration = Duration::from_secs(8);
/// The nodes that download: those with the shortest delay.
pub const TRIED: usize = 4;
/// How much faster another must be than the one in use, in percent: a switch closes connections.
const GAIN: u64 = 120;

/// Bytes a second through the node at `index`; `None` when it does not get there.
pub fn measure(entry: &TestEntry, index: usize) -> Option<u64> {
    URLS.iter().find_map(|url| {
        let agent = agent(entry, &user(index), TIMEOUT)?;
        let start = Instant::now();
        let mut page = agent.get(*url).call().ok()?;
        let size = page.body_mut().with_config().limit(2 * SIZE).read_to_vec().ok()?.len() as u64;
        (size >= SIZE / 2).then(|| size * 1000 / (start.elapsed().as_millis() as u64).max(1))
    })
}

/// The one to use of those measured: the fastest, or `now` when that is about as fast.
pub fn choose<'a>(now: &str, measured: &'a [(String, u64)]) -> Option<&'a str> {
    let (best, speed) = measured.iter().max_by_key(|(_, speed)| *speed)?;
    let current = measured.iter().find(|(name, _)| name == now);
    let stays = current.filter(|(_, own)| speed * 100 < own * GAIN);
    Some(stays.map_or(best, |(name, _)| name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_only_for_a_clear_gain() {
        let speeds = |all: &[(&str, u64)]| all.iter().map(|(n, s)| (n.to_string(), *s)).collect::<Vec<_>>();
        assert_eq!(choose("a", &[]), None);
        assert_eq!(choose("a", &speeds(&[("a", 100), ("b", 115)])), Some("a"));
        assert_eq!(choose("a", &speeds(&[("a", 100), ("b", 125), ("c", 90)])), Some("b"));
        // One that did not get there is not among them.
        assert_eq!(choose("gone", &speeds(&[("b", 1), ("c", 2)])), Some("c"));
    }

    #[test]
    fn needs_most_of_the_download() {
        let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        assert_eq!(measure(&TestEntry { port: free, password: "p".into() }, 0), None);
    }
}
