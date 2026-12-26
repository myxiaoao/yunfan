//! The subscriptions with their nodes.

use super::in_dir;
use crate::{backups, journal, kernel, rules, services, subscriptions};
use core_lib::tr;
use nsh_core::prelude::*;

/// A subscription and its nodes.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Subscription {
    /// Its key.
    pub id: String,
    /// The name the user gave it.
    pub name: String,
    /// The host it is downloaded from. The full address is a secret.
    pub host: String,
    /// Whether its nodes were put in by hand, so there is nothing to download.
    pub manual: bool,
    /// Whether its nodes are in the groups.
    pub enabled: bool,
    /// Minutes between updates; `null` updates by hand only.
    pub interval: Option<u32>,
    /// Unix milliseconds of the last success.
    pub updated: Option<f64>,
    /// Why the last update failed; the nodes are then older.
    pub error: Option<String>,
    /// Failed downloads since the last success.
    pub failures: u32,
    /// Bytes used, when the provider tells.
    pub used: Option<f64>,
    /// Bytes allowed, when the provider tells.
    pub total: Option<f64>,
    /// Unix milliseconds of its end, when the provider tells.
    pub expire: Option<f64>,
    /// Unix milliseconds when the traffic is used up at the pace of the last days, unless it ends before.
    pub runs_out: Option<f64>,
    /// What the last update that changed its nodes changed.
    pub news: Option<News>,
    /// What the provider wrote in the place of nodes, such as the traffic that is left.
    pub notices: Vec<String>,
    /// All its nodes, the unusable ones too.
    pub nodes: Vec<Node>,
    /// Rules that came along and are not used.
    pub rules: u32,
    /// Policy groups that came along and are not used.
    pub groups: u32,
    /// Whether its rules and groups were brought in, which can be done again.
    pub brought_in: bool,
}

/// Which nodes an update brought and took away.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct News {
    /// Unix milliseconds.
    pub at: f64,
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub renamed: Vec<Renamed>,
}

/// The same node under another name.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Renamed {
    pub old: String,
    pub new: String,
}

/// A node of a subscription.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Node {
    /// Its name.
    pub name: String,
    /// Its protocol.
    pub protocol: String,
    /// Why it cannot be used.
    pub issue: Option<String>,
    /// What tells it from the others of its subscription, or `null` when it cannot be used.
    pub key: Option<String>,
    /// Whether the user took it out of use.
    pub hidden: bool,
    /// The entry and the landing of a chain; empty for any other.
    pub chain: Vec<String>,
}

/// The user's subscriptions. A change reaches a running kernel before the call resolves.
#[module]
pub struct Subscriptions;

#[module]
impl Subscriptions {
    /// All of them, in the order they were added.
    pub async fn list() -> Result<Vec<Subscription>, String> {
        let subscriptions = in_dir(subscriptions::load).await?;
        let mut skipped = kernel::skipped();
        skipped.extend(core_lib::config::broken_chains(&subscriptions, &skipped));
        Ok(subscriptions.into_iter().map(|s| describe(s, &skipped)).collect())
    }

    /// Adds one and downloads it.
    pub async fn add(name: String, url: String) -> Result<(), String> {
        in_dir(move |dir| {
            backups::keep(dir)?;
            subscriptions::put_to_use(dir, || {
                let id = subscriptions::change(dir, |store| Ok(store.add(&name, url.trim())?.id.clone()))?;
                subscriptions::update(dir, |s| s.id == id)
            })
        })
        .await
    }

    /// Adds nodes from share links, one to a line, that no address gives.
    pub async fn add_manual(name: String, links: String) -> Result<(), String> {
        change_nodes(move |store| store.add_manual(&name, &links)).await
    }

    /// Adds more nodes to those put in by hand.
    pub async fn add_nodes(id: String, links: String) -> Result<(), String> {
        change_nodes(move |store| store.add_nodes(&id, &links)).await
    }

    /// Adds a node that goes in by one node and comes out of another, given by their names among the members of
    /// the groups. Without a `name` it is called after both.
    pub async fn add_chain(name: String, entry: String, landing: String) -> Result<(), String> {
        change_nodes(move |store| store.add_chain(&name, &entry, &landing)).await
    }

    /// Takes the nodes with these `keys` out of use, or brings them back. Updates leave that as it is.
    pub async fn hide_nodes(id: String, keys: Vec<String>, hidden: bool) -> Result<(), String> {
        change_nodes(move |store| keys.iter().try_for_each(|key| store.hide(&id, key, hidden))).await
    }

    /// Removes the node at `index` of those put in by hand, whose name is `name`.
    pub async fn remove_node(id: String, index: u32, name: String) -> Result<(), String> {
        change_nodes(move |store| store.remove_node(&id, index as usize, &name)).await
    }

    /// Changes the name, and with `url` the address, which is then downloaded.
    pub async fn edit(id: String, name: String, url: Option<String>) -> Result<(), String> {
        in_dir(move |dir| {
            let url = url.as_deref().map(str::trim).filter(|u| !u.is_empty());
            backups::keep(dir)?;
            let ((old, old_url), (new, new_url)) = subscriptions::change(dir, |store| {
                let now = |store: &core_lib::subscription::Store| {
                    let own = store.subscriptions.iter().find(|s| s.id == id);
                    own.map(|s| (s.name.clone(), s.url.clone())).unwrap_or_default()
                };
                let old = now(store);
                store.edit(&id, &name, url)?;
                Ok((old, now(store)))
            })?;
            let follow = |(old, old_url): (&str, &str), (new, new_url): (&str, &str)| {
                if old_url != new_url {
                    rules::follow_address(dir, old_url, new_url)?;
                }
                if old != new {
                    rules::follow_subscription(dir, old, new)?;
                    services::rename(dir, old, new)?;
                }
                anyhow::Ok(())
            };
            follow((&old, &old_url), (&new, &new_url))?;
            if old != new {
                kernel::apply_renamed(dir, &old, &new).inspect_err(|_| {
                    // The kernel goes on with the name it had.
                    let back = subscriptions::edit(dir, &id, |s| (s.name, s.url) = (old.clone(), old_url.clone()))
                        .and_then(|()| {
                            subscriptions::change(dir, |store| {
                                store.follow_name(&new, &old);
                                Ok(())
                            })
                        });
                    let back = back.and_then(|()| follow((&new, &new_url), (&old, &old_url)));
                    let _ =
                        journal::failed(&tr!("订阅没有改回去", "The subscriptions could not be changed back"), back);
                })?;
            }
            if url.is_some() {
                subscriptions::put_to_use(dir, || subscriptions::update(dir, |s| s.id == id))?;
            }
            Ok(())
        })
        .await
    }

    /// Removes one with its nodes.
    pub async fn remove(id: String) -> Result<(), String> {
        in_dir(move |dir| {
            backups::keep(dir)?;
            let remove = |store: &mut core_lib::subscription::Store| {
                store.subscriptions.retain(|s| s.id != id);
                Ok(())
            };
            subscriptions::put_to_use(dir, || subscriptions::change_some(dir, remove))
        })
        .await
    }

    /// Puts its nodes in the groups, or takes them out.
    pub async fn set_enabled(id: String, enabled: bool) -> Result<(), String> {
        in_dir(move |dir| {
            backups::keep(dir)?;
            subscriptions::put_to_use(dir, || {
                subscriptions::edit(dir, &id, |s| s.enabled = enabled)?;
                Ok(vec![id])
            })
        })
        .await
    }

    /// Sets the minutes between updates; `null` for by hand only.
    pub async fn set_interval(id: String, minutes: Option<u32>) -> Result<(), String> {
        in_dir(move |dir| {
            backups::keep(dir)?;
            subscriptions::edit(dir, &id, |s| s.interval = minutes.map(u64::from))
        })
        .await
    }

    /// Downloads one now. A failed download is in its `error`.
    pub async fn update(id: String) -> Result<(), String> {
        in_dir(move |dir| subscriptions::put_to_use(dir, || subscriptions::update(dir, |s| s.id == id))).await
    }

    /// Downloads all that are in use. Failed downloads are in their `error`.
    pub async fn update_all() -> Result<(), String> {
        in_dir(|dir| subscriptions::put_to_use(dir, || subscriptions::update(dir, |s| s.enabled))).await
    }

    /// Downloads those whose interval is over; whether there were any.
    pub async fn update_due() -> Result<bool, String> {
        in_dir(|dir| {
            if !subscriptions::load(dir)?.iter().any(|s| s.is_due()) {
                return Ok(false);
            }
            subscriptions::put_to_use(dir, || subscriptions::update(dir, |s| s.is_due()))?;
            Ok(true)
        })
        .await
    }
}

/// Changes nodes put in by hand, and puts them to use.
async fn change_nodes(
    f: impl FnOnce(&mut core_lib::subscription::Store) -> anyhow::Result<()> + Send + 'static,
) -> Result<(), String> {
    in_dir(move |dir| {
        backups::keep(dir)?;
        subscriptions::put_to_use(dir, || subscriptions::change_some(dir, f))
    })
    .await
}

fn describe(s: core_lib::subscription::Subscription, skipped: &[core_lib::config::Skipped]) -> Subscription {
    let millis = |seconds: u64| seconds as f64 * 1000.0;
    let host = core_lib::subscription::host_of(&s.url);
    let manual = s.is_manual();
    let extras = if s.has_extras_in { Default::default() } else { s.extras };
    let tags = core_lib::config::tags(&s);
    let prefix = core_lib::config::tag_prefix(&s.name);
    let nodes = s.nodes.iter().cloned().zip(tags).map(|(n, tag)| {
        let refused = skipped.iter().find(|k| Some(&k.tag) == tag.as_ref()).map(|k| k.reason.clone());
        let outbound = n.outbound.as_ref().ok();
        // One that came with its entry is the landing itself.
        let own = || Some((core_lib::chain::own_entry(outbound?, &s.name)?, tag.clone()?));
        let ends = outbound.and_then(core_lib::chain::ends).or_else(own);
        Node {
            hidden: tag.as_ref().is_some_and(|t| s.hidden.iter().any(|h| t.strip_prefix(&prefix) == Some(h))),
            key: tag.and_then(|t| t.strip_prefix(&prefix).map(str::to_owned)),
            chain: ends.map(|(entry, landing)| vec![entry, landing]).unwrap_or_default(),
            name: n.name,
            protocol: n.protocol,
            issue: n.outbound.err().or(refused),
        }
    });
    let nodes = nodes.collect();
    Subscription {
        notices: s.notices.clone(),
        runs_out: s.runs_out().map(millis),
        nodes,
        rules: extras.rules as u32,
        groups: extras.groups as u32,
        brought_in: s.has_extras_in,
        host: host.to_owned(),
        manual,
        failures: s.failures,
        enabled: s.enabled,
        interval: s.interval.map(|m| m as u32),
        updated: s.updated.map(millis),
        news: s.news.map(|n| News {
            at: millis(n.at),
            added: n.added,
            removed: n.removed,
            renamed: n.renamed.into_iter().map(|(old, new)| Renamed { old, new }).collect(),
        }),
        error: s.error,
        used: s.usage.as_ref().map(|u| (u.upload + u.download) as f64),
        total: s.usage.as_ref().and_then(|u| u.total).map(|n| n as f64),
        expire: s.usage.as_ref().and_then(|u| u.expire).map(millis),
        name: s.name,
        id: s.id,
    }
}
