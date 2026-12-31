//! Backups on a server of the user's.

use super::in_dir;
use crate::{backups, updates};
use core_lib::webdav::{self, Place};
use nsh_core::prelude::*;

/// Where they go. The passwords stay out of it.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct WebdavPlace {
    /// The address of the folder, or empty without any.
    pub url: String,
    pub user: String,
    /// Hours between them, or `null` for those by hand only.
    pub hours: Option<u32>,
    /// Unix milliseconds of the last one, or `null` before it.
    pub done: Option<f64>,
    /// Why the last try failed, or `null`.
    pub error: Option<String>,
    /// Failures since the last one.
    pub failures: u32,
}

/// A backup on the server.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct WebdavCopy {
    /// Names it for `restore`.
    pub name: String,
    /// Unix milliseconds.
    pub time: f64,
    /// Whether it is of this Mac.
    pub own: bool,
}

/// Backups on a server, over WebDAV. Nobody can read them without the password for them.
#[module]
pub struct Webdav;

#[module]
impl Webdav {
    /// Where they go now.
    pub async fn get() -> Result<WebdavPlace, String> {
        in_dir(|dir| {
            let place = Place::load(dir)?;
            Ok(WebdavPlace {
                url: place.url,
                user: place.user,
                hours: place.hours.map(|h| h as u32),
                done: place.done.map(|at| at as f64 * 1000.0),
                error: place.error,
                failures: place.failures,
            })
        })
        .await
    }

    /// Changes that. An empty password, for the server or the backups as `lock`, is the one before.
    pub async fn set(
        url: String,
        user: String,
        password: String,
        lock: String,
        hours: Option<u32>,
    ) -> Result<(), String> {
        in_dir(move |dir| Place::load(dir)?.changed(&url, &user, &password, &lock, hours.map(u64::from))?.save(dir))
            .await
    }

    /// Forgets the server. What is there stays.
    pub async fn forget() -> Result<(), String> {
        in_dir(|dir| Place::load(dir).unwrap_or_default().forgotten().save(dir)).await
    }

    /// Makes one now.
    pub async fn back_up() -> Result<(), String> {
        in_dir(|dir| backups::send(dir, false)).await
    }

    /// Makes one when it is time and anything changed; whether it was time.
    pub async fn back_up_if_due() -> Result<bool, String> {
        in_dir(|dir| {
            let is_due = Place::load(dir)?.is_due(core_lib::subscription::now());
            if is_due {
                backups::send(dir, true)?;
            }
            Ok(is_due)
        })
        .await
    }

    /// Those on the server, the newest first.
    pub async fn copies() -> Result<Vec<WebdavCopy>, String> {
        let copy = |c: webdav::Copy| WebdavCopy { name: c.name, time: c.time as f64, own: c.own };
        in_dir(move |dir| Ok(Place::load(dir)?.copies(&updates::ways())?.into_iter().map(copy).collect())).await
    }

    /// Goes back to one. What there is now is kept as a backup itself.
    pub async fn restore(name: String) -> Result<(), String> {
        in_dir(move |dir| backups::take(dir, &Place::load(dir)?.get(&name, &updates::ways())?)).await
    }
}
