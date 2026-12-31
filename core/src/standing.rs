//! What the app's log tells of the way to the Tailscale network: when it is there, when it breaks off, and what it
//! waits for. The kernel says none of this.

use crate::tr;
use std::time::{Duration, Instant};

/// So often it is asked for while something may change soon, and otherwise.
const SOON: Duration = Duration::from_secs(2);
const LATER: Duration = Duration::from_secs(60);
/// While it waits for somebody: with the login it may be in another network, whose devices are to have nothing yet.
const WAITING: Duration = Duration::from_secs(10);
/// It usually takes some ten seconds.
const LONG: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Standing {
    Off,
    Connecting,
    On,
    /// It waits for a login, or for the administrator of the network.
    Login,
    Approval,
    /// The kernel cannot read the login.
    Locked,
}

/// A line for the log.
#[derive(Debug, PartialEq)]
pub struct Note {
    pub is_problem: bool,
    pub text: String,
}

/// What was told, from one start to the next of what connects.
#[derive(Debug)]
pub struct Watch {
    /// Since when it is on its way.
    since: Instant,
    /// What was found last, and what the log has.
    seen: Option<Standing>,
    told: Option<Standing>,
    is_late: bool,
}

impl Watch {
    /// The kernel starts, has loaded its config again or wakes up at `now`, and connects anew.
    pub fn new(now: Instant) -> Self {
        Self { since: now, seen: None, told: None, is_late: false }
    }

    /// Takes in how it stands `now`, and gives what is news.
    pub fn note(&mut self, standing: Standing, now: Instant) -> Option<Note> {
        let before = self.seen.replace(standing);
        let took = now.saturating_duration_since(self.since);
        if standing == Standing::Connecting && self.told != Some(Standing::On) {
            let is_news = took >= LONG && !std::mem::replace(&mut self.is_late, took >= LONG);
            let text = || tr!("Tailscale 过了 1 分钟还没有连上", "Tailscale is still not connected after a minute");
            return is_news.then(|| Note { is_problem: true, text: text() });
        }
        // It can be away for a moment.
        let is_sure = standing != Standing::Connecting || before == Some(standing);
        if self.told == Some(standing) || !is_sure {
            return None;
        }
        self.told = Some(standing);
        let note = |is_problem, text| Some(Note { is_problem, text });
        match standing {
            Standing::Off => None,
            Standing::Connecting => {
                *self = Self { seen: self.seen, ..Self::new(now) };
                note(true, tr!("Tailscale 的连接断开了", "The connection to Tailscale broke off"))
            }
            Standing::On => note(
                false,
                tr!("Tailscale 已连接，用时 {} 秒", "Tailscale connected after {} s", took.as_secs().max(1)),
            ),
            Standing::Login => note(true, tr!("Tailscale 需要登录", "Tailscale needs a login")),
            Standing::Approval => note(
                true,
                tr!("Tailscale 在等管理员批准这台电脑", "Tailscale waits for an administrator to approve this Mac"),
            ),
            Standing::Locked => {
                note(true, tr!("内核读不了 Tailscale 的登录信息", "The kernel cannot read the Tailscale login"))
            }
        }
    }

    /// How long until it is worth another look.
    pub fn pause(&self, now: Instant) -> Duration {
        if matches!(self.seen, Some(Standing::Login | Standing::Approval)) {
            return WAITING;
        }
        if self.seen.is_some() && self.seen == self.told {
            return LATER;
        }
        // It may have broken off just now.
        let is_new = self.told == Some(Standing::On) || now.saturating_duration_since(self.since) < LONG;
        if is_new { SOON } else { LATER }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Standing::*;

    /// What is told of these, each seconds after the start.
    fn told(all: &[(u64, Standing)]) -> Vec<(u64, bool)> {
        let start = Instant::now();
        let mut watch = Watch::new(start);
        let notes = all.iter().filter_map(|(at, standing)| {
            let note = watch.note(*standing, start + Duration::from_secs(*at))?;
            Some((*at, note.is_problem))
        });
        notes.collect()
    }

    #[test]
    fn tells_each_change_once() {
        assert_eq!(told(&[(1, Connecting), (9, On), (70, On)]), [(9, false)]);
        assert_eq!(told(&[(1, Login), (3, Login), (30, Connecting), (33, On)]), [(1, true), (33, false)]);
        assert_eq!(told(&[(1, Off), (60, Off)]), []);
        // A look in between that finds nothing is no end of it.
        assert_eq!(told(&[(1, On), (61, Connecting), (63, On)]), [(1, false)]);
        assert_eq!(
            told(&[(1, On), (61, Connecting), (63, Connecting), (90, On)]),
            [(1, false), (63, true), (90, false)]
        );
        // One that takes long is told of once, and when it is there after all.
        assert_eq!(
            told(&[(1, Connecting), (62, Connecting), (122, Connecting), (300, On)]),
            [(62, true), (300, false)]
        );
    }

    #[test]
    fn counts_from_where_it_broke_off() {
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        let mut watch = Watch::new(start);
        assert!(watch.note(On, at(8)).unwrap().text.contains(" 8 "));
        assert_eq!(watch.pause(at(8)), LATER);
        assert_eq!((watch.note(Connecting, at(68)), watch.pause(at(68))), (None, SOON));
        watch.note(Connecting, at(70)).unwrap();
        assert_eq!((watch.pause(at(70)), watch.pause(at(131))), (SOON, LATER));
        assert!(watch.note(On, at(75)).unwrap().text.contains(" 5 "));
        watch.note(Login, at(135)).unwrap();
        assert_eq!(watch.pause(at(135)), WAITING);
    }
}
