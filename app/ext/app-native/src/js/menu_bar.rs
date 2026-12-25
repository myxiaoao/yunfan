//! The icon in the menu bar.

use crate::menu_bar;
use nsh_core::prelude::*;

/// What NSH cannot show in the menu bar. The menu is `Tray`'s.
#[module]
pub struct MenuBar;

#[module]
impl MenuBar {
    /// Shows whether the kernel runs, and the speed beside that in a few letters, or none when it is empty.
    pub async fn show(running: bool, upload: String, download: String) -> Result<(), String> {
        let speed = (!upload.is_empty()).then_some([upload, download]);
        run_on_main_thread(move || menu_bar::show(running, speed)).await.map_err(|e| e.to_string())
    }
}
