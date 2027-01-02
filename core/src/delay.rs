//! Delay tests of single nodes.
//!
//! The kernel's own test counts the time to connect. This one asks twice over one connection and
//! times the second answer, which tells how fast the line is once it is open, unless the user wants
//! the numbers that most other apps show.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// What is asked for unless the user says otherwise.
pub const URL: &str = "https://www.gstatic.com/generate_204";
/// Answers without a node, unless the network itself is down.
const DIRECT_URL: &str = "http://connect.rom.miui.com/generate_204";
const TIMEOUT: Duration = Duration::from_secs(5);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(60);
const WORKERS: usize = 32;

/// The kernel's inbound for tests, where the user name chooses the node.
#[derive(Debug, Clone)]
pub struct TestEntry {
    pub port: u16,
    pub password: String,
}

/// The name that stands for the node at `index` of the config: tags may hold any character.
pub fn user(index: usize) -> String {
    format!("node-{index}")
}

/// The name that stands for the way downloads take.
pub(crate) const DOWNLOAD: &str = "download";

/// The name that stands for the way to the relays of Tailscale.
pub(crate) const RELAY: &str = "relay";

/// The proxy for the kernel itself to connect to those relays by. Before 1.15 its config has no place for that, but its
/// Tailscale goes by what the environment says.
pub fn relay_proxy(entry: &TestEntry) -> String {
    format!("http://{RELAY}:{}@127.0.0.1:{}", entry.password, entry.port)
}

/// What is asked for, and whether the time to connect counts.
#[derive(Debug, Clone, PartialEq)]
pub struct Test {
    pub url: String,
    pub connects: bool,
}

/// Measures the nodes at `indexes`, many at a time, and reports each as it is done: milliseconds, or `None` for one
/// that does not answer.
pub fn measure_all(entry: &TestEntry, test: &Test, indexes: &[usize], done: impl Fn(usize, Option<u32>) + Sync) {
    for_each(WORKERS, indexes, |index| {
        let agent = agent(entry, &user(index), TIMEOUT);
        done(index, agent.and_then(|a| if test.connects { answer(&a, &test.url) } else { time(&a, &test.url) }))
    });
}

/// Calls `f` for all indexes, some at a time.
pub(crate) fn for_each(workers: usize, indexes: &[usize], f: impl Fn(usize) + Sync) {
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..workers.min(indexes.len()) {
            scope.spawn(|| {
                while let Some(&index) = indexes.get(next.fetch_add(1, Ordering::Relaxed)) {
                    f(index);
                }
            });
        }
    });
}

/// Whether the network works without any node. `index` is that of the direct way in the config.
pub fn is_online(entry: &TestEntry, index: usize) -> bool {
    agent(entry, &user(index), TIMEOUT).is_some_and(|a| a.get(DIRECT_URL).call().is_ok())
}

/// How a way to the network does when it is asked several times.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Quality {
    pub asked: u32,
    pub lost: u32,
    /// Milliseconds an answer takes on average; `None` without any.
    pub average: Option<u32>,
    /// Milliseconds from one answer to the next that they differ on average.
    pub jitter: u32,
}

impl Quality {
    /// `None` for each answer that did not come.
    fn of(answers: &[Option<u32>]) -> Self {
        let came: Vec<u32> = answers.iter().flatten().copied().collect();
        let mean = |sum: u32, count: usize| sum.checked_div(count as u32);
        let steps = came.windows(2).map(|pair| pair[0].abs_diff(pair[1]));
        Self {
            asked: answers.len() as u32,
            lost: (answers.len() - came.len()) as u32,
            average: mean(came.iter().sum(), came.len()),
            jitter: mean(steps.sum(), came.len().saturating_sub(1)).unwrap_or(0),
        }
    }
}

/// Milliseconds until `host` answers a new connection through the node at `index`, the one in the middle of
/// three; `None` when most do not come. Any answer will do, as few hosts have something at their root.
pub fn first_answer(entry: &TestEntry, index: usize, host: &str) -> Option<u32> {
    let proxy = format!("http://{}:{}@127.0.0.1:{}", user(index), entry.password, entry.port);
    let proxy = ureq::Proxy::new(&proxy).ok()?;
    let config = ureq::Agent::config_builder().proxy(Some(proxy)).timeout_global(Some(TIMEOUT));
    let config = config.http_status_as_error(false).max_redirects(0).build();
    let ask = || {
        let (agent, start) = (ureq::Agent::new_with_config(config.clone()), Instant::now());
        agent.head(format!("https://{host}/")).call().ok().map(|_| start.elapsed().as_millis() as u32)
    };
    let mut came: Vec<u32> = (0..3).filter_map(|_| ask()).collect();
    came.sort();
    came.get(came.len() / 2).copied().filter(|_| came.len() >= 2)
}

/// Asks for `url` through the node at `index` again and again, without waiting for the answers: a
/// dead node takes no longer than one that loses a single one.
pub fn quality(entry: &TestEntry, index: usize, url: &str) -> Quality {
    ask_often(|| measure(entry, &user(index), url))
}

fn ask_often(measure: impl Fn() -> Option<u32> + Sync) -> Quality {
    const TIMES: u32 = 6;
    const APART: Duration = Duration::from_millis(150);
    let ask = |i| {
        std::thread::sleep(APART * i);
        measure()
    };
    let answers: Vec<_> = std::thread::scope(|scope| {
        let ask = &ask;
        let asked: Vec<_> = (0..TIMES).map(|i| scope.spawn(move || ask(i))).collect();
        asked.into_iter().map(|a| a.join().ok().flatten()).collect()
    });
    Quality::of(&answers)
}

/// The same without a node. `index` is that of the direct way in the config.
pub fn direct_quality(entry: &TestEntry, index: usize) -> Quality {
    quality(entry, index, DIRECT_URL)
}

/// The same as this Mac asks for anything else, for a kernel without nodes, which has no entry for tests.
pub fn plain_quality() -> Quality {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(TIMEOUT)).build().into();
    ask_often(|| time(&agent, DIRECT_URL))
}

/// For downloads through the running kernel, the way the template has for them.
pub fn downloader(entry: &TestEntry) -> Option<ureq::Agent> {
    agent(entry, DOWNLOAD, DOWNLOAD_TIMEOUT)
}

pub(crate) fn agent(entry: &TestEntry, user: &str, timeout: Duration) -> Option<ureq::Agent> {
    let proxy = ureq::Proxy::new(&format!("http://{user}:{}@127.0.0.1:{}", entry.password, entry.port)).ok()?;
    Some(ureq::Agent::config_builder().proxy(Some(proxy)).timeout_global(Some(timeout)).build().into())
}

pub(crate) fn measure(entry: &TestEntry, user: &str, url: &str) -> Option<u32> {
    time(&agent(entry, user, TIMEOUT)?, url)
}

/// How long the second answer on one connection takes.
fn time(agent: &ureq::Agent, url: &str) -> Option<u32> {
    answer(agent, url)?;
    answer(agent, url)
}

/// How long the next answer takes, with the time to connect when the agent has no connection yet.
fn answer(agent: &ureq::Agent, url: &str) -> Option<u32> {
    let start = Instant::now();
    // Read to its end, or the connection is not used again.
    agent.get(url).call().ok()?.body_mut().read_to_vec().ok()?;
    Some((start.elapsed().as_millis() as u32).max(1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    /// A proxy whose first answer on a connection is slow. Returns how many connections it had.
    fn slow_start(listener: TcpListener) -> usize {
        listener.set_nonblocking(false).unwrap();
        let (stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut writer = stream;
        let mut answers = 0;
        while answers < 2 {
            let mut head = String::new();
            while !head.ends_with("\r\n\r\n") {
                if reader.read_line(&mut head).unwrap() == 0 {
                    return answers;
                }
            }
            if head.starts_with("CONNECT") {
                writer.write_all(b"HTTP/1.1 200 OK\r\n\r\n").unwrap();
                continue;
            }
            std::thread::sleep(Duration::from_millis(if answers == 0 { 400 } else { 20 }));
            writer.write_all(b"HTTP/1.1 204 No Content\r\n\r\n").unwrap();
            answers += 1;
        }
        answers
    }

    #[test]
    fn sums_up_several_answers() {
        let quality = Quality::of(&[Some(20), None, Some(30), Some(10)]);
        assert_eq!(quality, Quality { asked: 4, lost: 1, average: Some(20), jitter: 15 });
        assert_eq!(Quality::of(&[None, None]), Quality { asked: 2, lost: 2, ..Quality::default() });
    }

    #[test]
    fn times_the_second_answer_on_one_connection() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let entry = TestEntry { port: listener.local_addr().unwrap().port(), password: "p".into() };
        let server = std::thread::spawn(move || slow_start(listener));
        let delay = measure(&entry, "node-0", "http://delay.test/").unwrap();
        assert!((20..300).contains(&delay), "{delay}");
        assert_eq!(server.join().unwrap(), 2);
    }

    #[test]
    fn times_the_first_answer_where_connecting_counts() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let entry = TestEntry { port: listener.local_addr().unwrap().port(), password: "p".into() };
        let server = std::thread::spawn(move || slow_start(listener));
        let seen = std::sync::Mutex::new(vec![]);
        let test = Test { url: "http://delay.test/".into(), connects: true };
        measure_all(&entry, &test, &[0], |_, delay| seen.lock().unwrap().push(delay));
        let delay = seen.into_inner().unwrap()[0].unwrap();
        assert!(delay >= 400, "{delay}");
        assert_eq!(server.join().unwrap(), 1);
    }

    #[test]
    fn reports_every_node_when_none_answers() {
        let free = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let seen = std::sync::Mutex::new(vec![]);
        let test = Test { url: URL.into(), connects: false };
        measure_all(&TestEntry { port: free, password: "p".into() }, &test, &[0, 3, 5], |i, d| {
            seen.lock().unwrap().push((i, d))
        });
        let mut seen = seen.into_inner().unwrap();
        seen.sort();
        assert_eq!(seen, [(0, None), (3, None), (5, None)]);
    }
}
