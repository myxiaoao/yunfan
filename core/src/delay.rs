//! Delay tests of single nodes.
//!
//! The kernel's own test counts the time to connect. This one asks twice over one connection and
//! times the second answer, which tells how fast the line is once it is open.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

pub const URL: &str = "https://www.gstatic.com/generate_204";
/// Answers without a node, unless the network itself is down.
const DIRECT_URL: &str = "http://connect.rom.miui.com/generate_204";
const TIMEOUT: Duration = Duration::from_secs(5);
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

/// Measures the nodes at `indexes`, many at a time, and reports each as it is done: milliseconds,
/// or `None` for one that does not answer.
pub fn measure_all(entry: &TestEntry, indexes: &[usize], done: impl Fn(usize, Option<u32>) + Sync) {
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..WORKERS.min(indexes.len()) {
            scope.spawn(|| {
                while let Some(&index) = indexes.get(next.fetch_add(1, Ordering::Relaxed)) {
                    done(index, measure(entry, &user(index), URL));
                }
            });
        }
    });
}

/// Whether the network works without any node. `index` is that of the direct way in the config.
pub fn is_online(entry: &TestEntry, index: usize) -> bool {
    agent(entry, &user(index)).is_some_and(|a| a.get(DIRECT_URL).call().is_ok())
}

fn agent(entry: &TestEntry, user: &str) -> Option<ureq::Agent> {
    let proxy = ureq::Proxy::new(&format!("http://{user}:{}@127.0.0.1:{}", entry.password, entry.port)).ok()?;
    Some(ureq::Agent::config_builder().proxy(Some(proxy)).timeout_global(Some(TIMEOUT)).build().into())
}

fn measure(entry: &TestEntry, user: &str, url: &str) -> Option<u32> {
    let agent = agent(entry, user)?;
    let ask = || -> Option<Duration> {
        let start = Instant::now();
        // Read to its end, or the connection is not used again.
        agent.get(url).call().ok()?.body_mut().read_to_vec().ok()?;
        Some(start.elapsed())
    };
    ask()?;
    ask().map(|d| (d.as_millis() as u32).max(1))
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
    fn times_the_second_answer_on_one_connection() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let entry = TestEntry { port: listener.local_addr().unwrap().port(), password: "p".into() };
        let server = std::thread::spawn(move || slow_start(listener));
        let delay = measure(&entry, "node-0", "http://delay.test/").unwrap();
        assert!((20..300).contains(&delay), "{delay}");
        assert_eq!(server.join().unwrap(), 2);
    }

    #[test]
    fn reports_every_node_when_none_answers() {
        let free = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let seen = std::sync::Mutex::new(vec![]);
        measure_all(&TestEntry { port: free, password: "p".into() }, &[0, 3, 5], |i, d| {
            seen.lock().unwrap().push((i, d))
        });
        let mut seen = seen.into_inner().unwrap();
        seen.sort();
        assert_eq!(seen, [(0, None), (3, None), (5, None)]);
    }
}
