//! Changes of the user's rules.

use crate::kernel::{TEMPLATE_FILE, apply_template, load_template, lock};
use core_lib::subscription::write_private;
use serde_json::Value;
use std::path::Path;
use std::sync::Mutex;

static TEMPLATE: Mutex<()> = Mutex::new(());

/// Changes the template and puts it to use. One the kernel refuses is undone.
pub fn change(dir: &Path, f: impl FnOnce(&mut Value) -> anyhow::Result<()>) -> anyhow::Result<()> {
    let _template = lock(&TEMPLATE);
    std::fs::create_dir_all(dir)?;
    let before = load_template(dir)?;
    let mut after = before.clone();
    f(&mut after)?;
    let save = |template: &Value| write_private(&dir.join(TEMPLATE_FILE), &serde_json::to_vec_pretty(template)?);
    save(&after)?;
    apply_template(dir).inspect_err(|_| {
        let _ = save(&before);
    })
}
