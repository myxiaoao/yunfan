//! The relays before the ports with a limit.

use crate::journal;
use crate::kernel::lock;
use core_lib::ports::{self, Port};
use core_lib::relay::Relay;
use core_lib::tr;
use serde_json::Value;
use std::collections::HashMap;
use std::net::TcpListener;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

/// Where the kernel listens for each port with a limit. It stays, or the config would change with it.
static INNER: LazyLock<Mutex<HashMap<u16, u16>>> = LazyLock::new(Mutex::default);
/// With where each leads.
static OPEN: LazyLock<Mutex<HashMap<u16, (u16, Relay)>>> = LazyLock::new(Mutex::default);
/// The ports with a limit that another program has.
static TAKEN: Mutex<Vec<u16>> = Mutex::new(vec![]);
/// When those were tried last.
static TRIED: Mutex<Option<Instant>> = Mutex::new(None);
const AGAIN: Duration = Duration::from_secs(10);
/// A port the kernel has just left is free a moment later.
const TRIES: usize = 20;
const PAUSE: Duration = Duration::from_millis(100);

/// Has the kernel listen elsewhere for the ports with a limit.
pub fn step_back(template: &mut Value) -> anyhow::Result<()> {
    ports::step_back(template, |port| {
        if let Some(inner) = lock(&INNER).get(&port) {
            return Ok(*inner);
        }
        let inner = TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
        lock(&INNER).insert(port, inner);
        Ok(inner)
    })
}

/// Gives the ports back that the kernel is about to take: those without a limit any more.
pub fn release(ports: &[Port]) {
    let is_limited = |port: &u16| ports.iter().any(|p| p.port == *port && p.inner.is_some());
    lock(&OPEN).retain(|port, _| is_limited(port));
    lock(&INNER).retain(|port, _| is_limited(port));
}

/// Opens the ports with a limit once the kernel is there, and gives those that are open their limit.
pub fn open(ports: &[Port]) {
    let mut open = lock(&OPEN);
    let mut taken = vec![];
    for (port, inner) in ports.iter().filter_map(|p| Some((p, p.inner?))) {
        let limits = port.limit.bytes();
        // One comes back with the config it was in.
        lock(&INNER).insert(port.port, inner);
        if let Some((to, relay)) = open.get(&port.port) {
            if *to == inner {
                relay.set(limits);
                continue;
            }
            open.remove(&port.port);
        }
        let relay = (0..TRIES).find_map(|_| {
            let relay = Relay::open(port.port, inner, limits).ok();
            relay.or_else(|| {
                std::thread::sleep(PAUSE);
                None
            })
        });
        match relay {
            Some(relay) => drop(open.insert(port.port, (inner, relay))),
            None => taken.push(port.port),
        }
    }
    let mut before = lock(&TAKEN);
    for port in taken.iter().filter(|p| !before.contains(p)) {
        journal::warn(&tr!(
            "端口 {port} 被其他软件占用，没有打开",
            "Port {port} is used by another app and was not opened"
        ));
    }
    *before = taken;
}

/// Those another program has, so nobody gets through.
pub fn taken() -> Vec<u16> {
    lock(&TAKEN).clone()
}

/// Whether it is time to try those again, which it then is not for a while.
pub fn is_due() -> bool {
    let mut tried = lock(&TRIED);
    let is_due = !lock(&TAKEN).is_empty() && tried.is_none_or(|at| at.elapsed() > AGAIN);
    if is_due {
        *tried = Some(Instant::now());
    }
    is_due
}

/// For a kernel that ends.
pub fn close() {
    lock(&OPEN).clear();
    lock(&TAKEN).clear();
}
