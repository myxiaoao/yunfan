//! The language of what people read: messages, the log, and what other programs are told.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};

/// Tests read Chinese.
static ENGLISH: AtomicBool = AtomicBool::new(false);
/// Where macOS keeps the user's languages: for this app alone, and for all.
const DOMAINS: [&str; 2] = [crate::agent::APP, "-g"];

/// Which one the user wants.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Choice {
    /// The first of the user's that there is.
    #[default]
    System,
    En,
    Zh,
}

impl Choice {
    pub fn of(text: &str) -> Option<Self> {
        [Self::System, Self::En, Self::Zh].into_iter().find(|c| c.as_str() == text)
    }

    /// What the user chose in the app that keeps its files in this folder.
    pub fn saved(dir: &Path) -> Self {
        let settings = std::fs::read(dir.join("settings.json")).unwrap_or_default();
        let settings: Value = serde_json::from_slice(&settings).unwrap_or_default();
        settings["language"].as_str().and_then(Self::of).unwrap_or_default()
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::En => "en",
            Self::Zh => "zh",
        }
    }

    /// Has all that is said from now on in this one.
    pub fn apply(self) {
        let is_english = match self {
            Self::System => DOMAINS.iter().find_map(|domain| listed(domain)).as_deref().is_none_or(prefers_english),
            choice => choice == Self::En,
        };
        ENGLISH.store(is_english, Ordering::Relaxed);
    }
}

pub fn is_english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

fn listed(domain: &str) -> Option<String> {
    let output = Command::new("/usr/bin/defaults").args(["read", domain, "AppleLanguages"]).output().ok()?;
    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Of a list as `defaults` prints it. The window goes by the same: the first with words of its own, else English.
fn prefers_english(list: &str) -> bool {
    let mut tags = list.lines().map(|line| line.trim_matches([' ', '"', ',']));
    tags.find(|tag| tag.starts_with("zh") || tag.starts_with("en")).is_none_or(|tag| tag.starts_with("en"))
}

/// A text in the language in use: `tr!("还有 {n} 个", "{n} more")`, with arguments as in `format!`.
#[macro_export]
macro_rules! tr {
    ($zh:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        if $crate::language::is_english() { format!($en $(, $arg)*) } else { format!($zh $(, $arg)*) }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_the_first_language_there_is() {
        for (list, is_english) in [
            ("(\n    \"zh-Hans-CN\",\n    \"en-CN\"\n)", false),
            ("(\n    \"en-US\",\n    \"zh-Hans-US\"\n)", true),
            ("(\n    \"ja-JP\",\n    \"zh-Hant-TW\"\n)", false),
            ("(\n    \"fr-FR\"\n)", true),
        ] {
            assert_eq!(prefers_english(list), is_english, "{list}");
        }
        assert_eq!(Choice::of("zh"), Some(Choice::Zh));
        assert_eq!(Choice::of("fr"), None);
    }
}
