//! The Tailscale network this Mac is in by way of the kernel.

use crate::{journal, kernel, settings};
use anyhow::Context;
use core_lib::api::Api;
use core_lib::tailscale::{self, FOLDER};
use core_lib::tr;
use serde_json::Value;
use std::path::Path;

/// How this Mac stands with the network.
#[derive(Debug, Clone, PartialEq)]
pub enum State {
    Off,
    /// No kernel runs.
    Stopped,
    /// The keys are root's, and the kernel is not root any more.
    Locked,
    /// What the kernel says.
    Known(tailscale::State),
}

/// Whether the kernel can open the keys. It would not start at all with those of another.
pub fn is_open(dir: &Path) -> bool {
    settings::is_authorized(dir) || tailscale::is_own(&dir.join(FOLDER))
}

pub fn set_on(dir: &Path, on: bool) -> anyhow::Result<()> {
    settings::put_to_use(dir, |s| s.tailscale = on)?;
    journal::info(&if on {
        tr!("开启了 Tailscale", "Turned Tailscale on")
    } else {
        tr!("关闭了 Tailscale", "Turned Tailscale off")
    });
    Ok(())
}

pub fn state(dir: &Path) -> anyhow::Result<State> {
    if !settings::load(dir)?.tailscale {
        return Ok(State::Off);
    }
    let Ok(api) = kernel::api() else { return Ok(State::Stopped) };
    if !is_open(dir) {
        return Ok(State::Locked);
    }
    // One that was just turned on or off is not in the config yet, or not any more.
    let Ok(api) = client(dir, api) else { return Ok(State::Known(tailscale::State::default())) };
    Ok(State::Known(tailscale::state(&kernel::binary(dir), &api)?))
}

/// Takes this Mac out of the network, and turns it off: the kernel would ask for another login at once.
pub fn log_out(dir: &Path) -> anyhow::Result<()> {
    tailscale::log_out(&kernel::binary(dir), &client(dir, kernel::api()?)?)?;
    set_on(dir, false)
}

fn client(dir: &Path, api: Api) -> anyhow::Result<Api> {
    let config: Value = serde_json::from_slice(&std::fs::read(dir.join(kernel::CONFIG_FILE))?)?;
    let port = tailscale::port(&config).context(tr!("内核没有连接 Tailscale", "The kernel has no Tailscale"))?;
    Ok(Api { port, ..api })
}
