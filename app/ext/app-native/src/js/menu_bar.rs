//! The icon in the menu bar.

use crate::menu_bar;
use nsh_core::prelude::*;

/// What NSH cannot show in the menu bar. The menu is `Tray`'s.
#[module]
pub struct MenuBar;

#[module]
impl MenuBar {
    /// Shows whether the kernel runs, and two short lines beside that, or none when they are empty.
    pub async fn show(running: bool, upper: String, lower: String) -> Result<(), String> {
        let lines = (!upper.is_empty()).then_some([upper, lower]);
        run_on_main_thread(move || menu_bar::show(running, lines)).await.map_err(|e| e.to_string())
    }
}
