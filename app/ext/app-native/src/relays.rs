//! The relays before the ports with a limit.

use crate::journal;
use crate::kernel::lock;
use core_lib::ports::{self, Port};
use core_lib::relay::Relay;
use serde_json::Value;
use std::collections::HashMap;
use std::net::TcpListener;
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

/// Where the kernel listens for each port with a limit. It stays, or the config would change with it.
static INNER: LazyLock<Mutex<HashMap<u16, u16>>> = LazyLock::new(Mutex::default);
static OPEN: LazyLock<Mutex<HashMap<u16, Relay>>> = LazyLock::new(Mutex::default);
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
    for (port, inner) in ports.iter().filter_map(|p| Some((p, p.inner?))) {
        let limits = port.limit.bytes();
        if let Some(relay) = open.get(&port.port) {
            relay.set(limits);
            continue;
        }
        let relay = (0..TRIES).find_map(|_| {
            let relay = Relay::open(port.port, inner, limits).ok();
            relay.or_else(|| {
                std::thread::sleep(PAUSE);
                None
            })
        });
        match relay {
            Some(relay) => drop(open.insert(port.port, relay)),
            None => journal::warn(&format!("端口 {} 被其他软件占用，没有打开", port.port)),
        }
    }
}

/// For a kernel that ends.
pub fn close() {
    lock(&OPEN).clear();
}
