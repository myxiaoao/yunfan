//! The native side of the app: the kernel it runs, and the files the user's choices are in.

mod agent;
mod backups;
mod changes;
mod choices;
mod claim;
mod codes;
mod devices;
mod gateway;
mod groups;
mod import;
mod journal;
mod js;
mod kernel;
mod lan;
mod menu_bar;
mod networks;
mod records;
mod relays;
mod report;
mod rule_sets;
mod rules;
mod services;
mod settings;
mod speed;
mod subscriptions;
mod taildrop;
mod tailscale;
mod updates;

use js::{
    agent::Agent, agent::Exits, backups::Backups, codes::Codes, devices::Devices, devices::Gateway, imports::Imports,
    kernel::Kernel, menu_bar::MenuBar, networks::Networks, policies::Policies, ports::Ports, rules::RuleSets,
    rules::Rules, settings::Settings, settings::Updates, subscriptions::Subscriptions, tailscale::Tailscale,
    traffic::Traffic, webdav::Webdav,
};
use nsh_core::prelude::*;

#[native_module("app-native")]
fn native(registry: &mut Registry) {
    registry.module::<Kernel>().module::<Subscriptions>().module::<Settings>();
    registry.module::<Rules>().module::<Updates>().module::<Backups>().module::<Codes>().module::<Webdav>();
    registry.module::<RuleSets>().module::<Policies>().module::<Traffic>();
    registry
        .module::<Agent>()
        .module::<Exits>()
        .module::<Ports>()
        .module::<Imports>()
        .module::<Devices>()
        .module::<Gateway>()
        .module::<Networks>()
        .module::<Tailscale>()
        .module::<MenuBar>();
}
