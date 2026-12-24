//! The native side of the app: the kernel it runs, and the files the user's choices are in.

mod backups;
mod groups;
mod js;
mod kernel;
mod records;
mod rule_sets;
mod rules;
mod settings;
mod subscriptions;
mod updates;

use js::{backups::Backups, policies::Policies, subscriptions::Subscriptions};
use js::{kernel::Kernel, rules::RuleSets, rules::Rules, settings::Settings, settings::Updates, traffic::Traffic};
use nsh_core::prelude::*;

#[native_module("app-native")]
fn native(registry: &mut Registry) {
    registry.module::<Kernel>().module::<Subscriptions>().module::<Settings>();
    registry.module::<Rules>().module::<Updates>().module::<Backups>();
    registry.module::<RuleSets>().module::<Policies>().module::<Traffic>();
}
