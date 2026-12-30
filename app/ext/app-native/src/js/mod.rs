//! What the TSX imports from `app-native`. Each call works off the UI thread.

pub mod agent;
pub mod backups;
pub mod codes;
pub mod devices;
pub mod imports;
pub mod kernel;
pub mod menu_bar;
pub mod networks;
pub mod policies;
pub mod ports;
pub mod rules;
pub mod settings;
pub mod subscriptions;
pub mod tailscale;
pub mod traffic;
pub mod webdav;

use crate::journal;
use core_lib::tr;
use nsh_core::prelude::*;
use std::path::{Path, PathBuf};

async fn in_dir<R: Send + 'static>(f: impl FnOnce(&Path) -> anyhow::Result<R> + Send + 'static) -> Result<R, String> {
    let dir: PathBuf = nsh_core::data_dir().ok_or(tr!("没有数据目录", "There is no data folder"))?;
    journal::open(&dir);
    attempt(move || f(&dir)).await
}

async fn attempt<R: Send + 'static>(f: impl FnOnce() -> anyhow::Result<R> + Send + 'static) -> Result<R, String> {
    run(f).await?.map_err(|e| format!("{e:#}"))
}

async fn run<R: Send + 'static>(f: impl FnOnce() -> R + Send + 'static) -> Result<R, String> {
    blocking(f).await.map_err(|e| e.to_string())
}
