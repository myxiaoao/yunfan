//! Stands before a port of the kernel and lets only so much through a second, which the kernel cannot do
//! by itself. All connections of the port share what there is.

use crate::process;
use anyhow::Result;
use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

/// The most that goes at once. Less for a slow port, or it would go in bursts.
const CHUNK: usize = 32 << 10;
const LEAST: usize = 1 << 10;
/// How much of a second a rest may be saved up for.
const BURST: f64 = 0.1;
/// A thread only copies.
const STACK: usize = 128 << 10;

/// Bytes a second each way; 0 for no limit.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Limits {
    pub down: u64,
    pub up: u64,
}

/// What may go one way.
#[derive(Default)]
struct Bucket {
    rate: AtomicU64,
    /// The bytes there are, less than none while it owes some, and when that was.
    level: Mutex<Option<(f64, Instant)>>,
}

impl Bucket {
    fn chunk(&self) -> usize {
        match self.rate.load(Ordering::Relaxed) {
            0 => CHUNK,
            rate => ((rate as f64 * BURST) as usize).clamp(LEAST, CHUNK),
        }
    }

    /// Takes this many bytes, and gives how long to wait for them.
    fn take(&self, bytes: usize, now: Instant) -> Duration {
        let rate = self.rate.load(Ordering::Relaxed) as f64;
        if rate == 0.0 {
            return Duration::ZERO;
        }
        let mut level = self.level.lock().unwrap_or_else(PoisonError::into_inner);
        let (before, at) = level.unwrap_or((rate * BURST, now));
        let filled = (before + now.saturating_duration_since(at).as_secs_f64() * rate).min(rate * BURST);
        let left = filled - bytes as f64;
        *level = Some((left, now));
        Duration::from_secs_f64((-left / rate).max(0.0))
    }
}

pub struct Relay {
    port: u16,
    down: Arc<Bucket>,
    up: Arc<Bucket>,
    has_ended: Arc<AtomicBool>,
}

impl Relay {
    /// Listens on `port` of this Mac for what goes to the kernel at `inner`.
    pub fn open(port: u16, inner: u16, limits: Limits) -> Result<Relay> {
        // Next to one that listens at all addresses it would get what is for that.
        if port != 0 && process::is_listened(port) {
            return Err(std::io::Error::from(ErrorKind::AddrInUse).into());
        }
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        let relay = Relay { port, down: Arc::default(), up: Arc::default(), has_ended: Arc::default() };
        relay.set(limits);
        let (down, up, has_ended) = (relay.down.clone(), relay.up.clone(), relay.has_ended.clone());
        thread::spawn(move || {
            for program in listener.incoming() {
                if has_ended.load(Ordering::Relaxed) {
                    break;
                }
                // Out of files, it would turn without a rest.
                let Ok(program) = program else {
                    thread::sleep(Duration::from_millis(100));
                    continue;
                };
                // The program sees that nobody is there, as without the relay.
                let Ok(kernel) = TcpStream::connect((Ipv4Addr::LOCALHOST, inner)) else { continue };
                let _ = connect(program, kernel, &down, &up);
            }
        });
        Ok(relay)
    }

    /// Other limits, for the connections there are too.
    pub fn set(&self, limits: Limits) {
        self.down.rate.store(limits.down, Ordering::Relaxed);
        self.up.rate.store(limits.up, Ordering::Relaxed);
    }
}

impl Drop for Relay {
    /// Gives the port back. Connections go on until either end closes them.
    fn drop(&mut self) {
        self.has_ended.store(true, Ordering::Relaxed);
        // It waits for a connection, so it gets one.
        let _ = TcpStream::connect((Ipv4Addr::LOCALHOST, self.port));
    }
}

fn connect(program: TcpStream, kernel: TcpStream, down: &Arc<Bucket>, up: &Arc<Bucket>) -> Result<()> {
    program.set_nodelay(true)?;
    kernel.set_nodelay(true)?;
    let ways = [(program.try_clone()?, kernel.try_clone()?, up.clone()), (kernel, program, down.clone())];
    for (from, to, bucket) in ways {
        thread::Builder::new().stack_size(STACK).spawn(move || {
            let _ = copy(&from, &to, &bucket);
            // The other way may go on: a program that has asked all still wants its answer.
            let _ = to.shutdown(Shutdown::Write);
        })?;
    }
    Ok(())
}

fn copy(mut from: &TcpStream, mut to: &TcpStream, bucket: &Bucket) -> std::io::Result<()> {
    let mut buffer = vec![0; CHUNK];
    loop {
        let read = match from.read(&mut buffer[..bucket.chunk()]) {
            Ok(0) => return Ok(()),
            Ok(read) => read,
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        thread::sleep(bucket.take(read, Instant::now()));
        to.write_all(&buffer[..read])?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lets_so_much_through_a_second() {
        let bucket = Bucket::default();
        let start = Instant::now();
        assert_eq!(bucket.take(1 << 30, start), Duration::ZERO);
        bucket.rate.store(100_000, Ordering::Relaxed);
        // A tenth of a second is there at first, then each byte takes its time.
        assert_eq!(bucket.take(10_000, start), Duration::ZERO);
        assert_eq!(bucket.take(50_000, start), Duration::from_millis(500));
        assert_eq!(bucket.take(50_000, start), Duration::from_millis(1000));
        // A long rest saves up no more than that.
        let later = start + Duration::from_secs(60);
        assert_eq!(bucket.take(20_000, later), Duration::from_millis(100));
        assert_eq!((bucket.chunk(), Bucket::default().chunk()), (10_000, CHUNK));
    }

    /// Sends as much as it is asked for to each that connects, then waits for its word.
    fn source(size: usize) -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                thread::spawn(move || {
                    let mut word = String::new();
                    stream.read_to_string(&mut word).unwrap();
                    stream.write_all(&vec![7; size]).unwrap();
                    stream.write_all(word.as_bytes()).unwrap();
                });
            }
        });
        port
    }

    #[test]
    fn shares_the_limit_and_gives_the_port_back() {
        let (source, limits) = (source(200_000), Limits { down: 400_000, up: 0 });
        // The system gives none of these to who asks for any, as the tests beside this one do.
        let (free, relay) = (20_000..).find_map(|port| Some((port, Relay::open(port, source, limits).ok()?))).unwrap();
        let get = move || {
            let mut stream = TcpStream::connect(("127.0.0.1", free)).unwrap();
            stream.write_all(b"word").unwrap();
            stream.shutdown(Shutdown::Write).unwrap();
            let mut all = vec![];
            stream.read_to_end(&mut all).unwrap();
            assert!(all.len() == 200_004 && all.ends_with(b"word"));
        };
        let start = Instant::now();
        let both = [thread::spawn(get), thread::spawn(get)];
        both.into_iter().for_each(|t| t.join().unwrap());
        // 400 KB at 400 KB a second, less the tenth there was.
        let took = start.elapsed().as_secs_f64();
        assert!((0.8..1.6).contains(&took), "{took}");

        relay.set(Limits::default());
        let start = Instant::now();
        get();
        assert!(start.elapsed() < Duration::from_millis(300));
        drop(relay);
        thread::sleep(Duration::from_millis(100));
        assert!(TcpListener::bind(("127.0.0.1", free)).is_ok());
    }
}
