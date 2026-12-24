//! How much went through the kernel in the last days.

use super::in_dir;
use crate::records;
use core_lib::traffic::{Moved, Traffic as Stored, date};
use nsh_core::prelude::*;

/// What moved by one name: a node, a program or a day.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct Share {
    /// The node, the program, which is empty when it is not known, or the day as `YYYY-MM-DD`.
    pub name: String,
    /// Bytes.
    pub upload: f64,
    /// Bytes.
    pub download: f64,
}

/// The traffic of some days.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct TrafficSummary {
    /// Bytes.
    pub upload: f64,
    /// Bytes.
    pub download: f64,
    /// The one that moved the most first.
    pub nodes: Vec<Share>,
    /// The one that moved the most first.
    pub programs: Vec<Share>,
    /// Oldest first, days without traffic left out.
    pub days: Vec<Share>,
}

/// The traffic, counted while the app runs and kept for 90 days.
#[module]
pub struct Traffic;

#[module]
impl Traffic {
    /// That of today and the days before, `days` in all.
    pub async fn summary(days: u32) -> Result<TrafficSummary, String> {
        let from = date(days.saturating_sub(1));
        let sum = in_dir(move |dir| Ok(records::with(dir, |r| r.traffic.summary(&from)))).await?;
        let share = |(name, Moved(up, down))| Share { name, upload: up as f64, download: down as f64 };
        let shares = |all: Vec<(String, Moved)>| all.into_iter().map(share).collect();
        Ok(TrafficSummary {
            upload: sum.total.0 as f64,
            download: sum.total.1 as f64,
            nodes: shares(sum.nodes),
            programs: shares(sum.programs),
            days: shares(sum.days),
        })
    }

    /// Forgets all of it.
    pub async fn clear() -> Result<(), String> {
        in_dir(|dir| {
            records::with(dir, |r| r.traffic = Stored::default());
            records::save(dir);
            Ok(())
        })
        .await
    }
}
