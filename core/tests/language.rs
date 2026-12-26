//! What is said in English. A file of its own, as the language is that of the whole program.

use core_lib::language::Choice;
use core_lib::{changes, journal, log, rules};
use serde_json::json;

#[test]
fn speaks_english() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("settings.json"), r#"{ "language": "en" }"#).unwrap();
    assert_eq!(Choice::saved(dir.path()), Choice::En);
    Choice::saved(dir.path()).apply();

    let template = json!({
        "outbounds": [{ "type": "direct", "tag": "DIRECT" }],
        "route": { "rules": [{ "domain_suffix": ["a.example"], "action": "route", "outbound": "DIRECT" }], "final": "DIRECT" },
    });
    let labels: Vec<_> = rules::list(&template).into_iter().map(|r| r.label).collect();
    assert_eq!(labels, ["Domain", "Other traffic"]);
    let wrong = changes::read(&json!([])).unwrap_err().to_string();
    assert!(wrong.starts_with("You can make 1 to "), "{wrong}");

    // Wakes noted in both languages are still one line.
    std::fs::write(dir.path().join("app.log"), "+0800 2026-01-02 03:04:05 INFO 睡眠 61 秒后重置了网络\n").unwrap();
    journal::add(dir.path(), "INFO", &journal::woke(600)).unwrap();
    let lines = journal::search(dir.path(), &log::Search::new(""), 9).unwrap();
    assert_eq!(lines.len(), 1);
    assert!(lines[0].message.ends_with(" (2 times since 01-02 03:04)"), "{}", lines[0].message);
}
