//! From the user's template to a config for the kernel, all the way. The steps build on each other: some leave
//! a note in the template for a later one, and their order counts.

use crate::api::Api;
use crate::config::{self, Built, Skipped};
use crate::delay::TestEntry;
use crate::groups::{self, Group, Places};
use crate::lan::{self, Login, Share};
use crate::ports::{self, Port};
use crate::slots::{self, Slots};
use crate::subscription::Subscription;
use crate::tailscale::{self, Tailnet};
use crate::{kernel, rule_groups, rule_sets, rules};
use anyhow::Result;
use serde_json::{Value, json};
use std::net::{IpAddr, Ipv4Addr};
use std::path::Path;

/// What the kernel remembers: the members the user chose, and its answers for names.
pub const CACHE_FILE: &str = "cache.db";

/// What a config takes from the settings and from this Mac, besides the template and the nodes.
pub struct Facts<'a> {
    /// Where the files of the rules and the rule sets are.
    pub dir: &'a Path,
    /// Unix seconds. Rules that ended by then do not count.
    pub now: u64,
    /// `None` leaves out what the template has for one.
    pub tun: Option<Tun>,
    pub share: Share,
    pub login: Option<&'a Login>,
    pub tailnet: Option<Tailnet<'a>>,
    /// Those of this Mac in its networks.
    pub addresses: &'a [Ipv4Addr],
    /// Where the nodes come out, for groups that go by that.
    pub places: &'a Places,
    pub api: &'a Api,
    pub test: &'a TestEntry,
    /// The files of the running kernel. Changes that fit them leave its config as it is.
    pub running: Option<&'a Slots>,
}

#[derive(Default)]
pub struct Tun {
    /// Takes IPv6 too, to refuse it.
    pub block_ipv6: bool,
    /// Who to ask for the names of the local network, when the system does not.
    pub router: Option<IpAddr>,
}

/// A config but for the nodes, and what the app has to know of it.
pub struct Draft<'a> {
    template: Value,
    test: &'a TestEntry,
    dir: &'a Path,
    pub slots: Slots,
    /// The policy groups as the user made them.
    pub policies: Vec<Group>,
    /// The ports with a way of their own, and where the kernel listens for those with a limit.
    pub ports: Vec<Port>,
    /// Where global mode sends everything.
    pub global: Option<String>,
    /// When the next rule ends, in unix seconds, or one ended that is still in the template.
    pub next_end: Option<u64>,
}

/// `inner` gives where the kernel is to listen for a port with a limit.
pub fn draft<'a>(mut template: Value, facts: &Facts<'a>, inner: impl FnMut(u16) -> Result<u16>) -> Result<Draft<'a>> {
    let next_end = rules::next_end(&template);
    // They stay in the user's template until they are taken out there.
    rules::expire(&mut template, facts.now)?;
    let policies = groups::list(&template);
    // The log page needs the times, and what each connection matched.
    template["log"] = json!({ "level": "info", "timestamp": true });
    // Before the modes, which copy the rules that lead to locked groups.
    rule_groups::leave_out_paused(&mut template)?;
    rules::add_modes(&mut template)?;
    rule_sets::use_files(&mut template, facts.dir);
    groups::place(&mut template, facts.places);
    match &facts.tun {
        None => config::remove_tun(&mut template),
        Some(tun) => {
            if tun.block_ipv6 {
                config::block_ipv6(&mut template);
            }
            if let Some(router) = tun.router {
                config::ask_router(&mut template, router);
            }
        }
    }
    // After that, as only a TUN that is left can take what other devices send on.
    lan::share(&mut template, facts.share, facts.addresses, facts.login);
    if let Some(tailnet) = &facts.tailnet {
        tailscale::join(&mut template, tailnet, facts.api);
    }
    template["experimental"] = json!({
        "clash_api": {
            "external_controller": format!("127.0.0.1:{}", facts.api.port),
            "secret": facts.api.secret,
        },
        "cache_file": { "enabled": true, "path": CACHE_FILE, "store_fakeip": true, "store_dns": true },
    });
    config::hurry_dns(&mut template);
    ports::step_back(&mut template, inner)?;
    let (ports, global) = (ports::list(&template), rules::global(&template));
    // Last, as it moves the rules to files.
    let slots = slots::arrange(&mut template, facts.dir, facts.running)?;
    Ok(Draft { template, test: facts.test, dir: facts.dir, slots, policies, ports, global, next_end })
}

impl Draft<'_> {
    /// The config as it would be written, without asking the kernel. `skipped` holds nodes it refused before.
    pub fn render(&self, subscriptions: &[Subscription], skipped: &[Skipped]) -> Result<(Built, Vec<u8>)> {
        kernel::render(&self.template, subscriptions, skipped, Some(self.test))
    }

    /// Writes a config that the kernel at `binary` accepts to `path`, and the files of its rules. Gives the
    /// nodes it does not take. After an error a kernel that runs has all it had.
    pub fn write(&self, binary: &Path, subscriptions: &[Subscription], path: &Path) -> Result<(Built, Vec<Skipped>)> {
        self.slots.check(self.dir, binary)?;
        // The check of the config reads the files, and the running kernel follows those it knows at once.
        self.slots.prepare(self.dir)?;
        let written = kernel::write_config(binary, &self.template, subscriptions, Some(self.test), path)?;
        self.slots.publish(self.dir)?;
        Ok(written)
    }
}
