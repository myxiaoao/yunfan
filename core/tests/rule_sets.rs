//! Downloads from a server of the test's own, with a script in the kernel's place.

use core_lib::rule_sets::{add, list, remove, update, use_files};
use serde_json::json;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

/// Serves `SRS` as `/good` with a version, busy when first asked, `<html>` as `/bad`, and nothing else.
fn serve() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let mut is_busy = true;
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let lines = BufReader::new(stream.try_clone().unwrap()).lines().map_while(Result::ok);
            let head: Vec<String> = lines.take_while(|l| !l.is_empty()).collect();
            let knows = head.iter().any(|l| l.eq_ignore_ascii_case("if-none-match: \"v1\""));
            let answer = match head[0].split(' ').nth(1).unwrap() {
                "/good" if std::mem::take(&mut is_busy) => "HTTP/1.1 429 Too Many Requests\r\nContent-Length: 0\r\n",
                "/good" if knows => "HTTP/1.1 304 Not Modified\r\n",
                "/good" => "HTTP/1.1 200 OK\r\nETag: \"v1\"\r\nContent-Length: 3\r\n",
                "/bad" => "HTTP/1.1 200 OK\r\nContent-Length: 6\r\n",
                _ => "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n",
            };
            let body = match (answer.contains("ETag"), answer.contains(": 6")) {
                (true, _) => "SRS",
                (_, true) => "<html>",
                _ => "",
            };
            write!(stream, "{answer}Connection: close\r\n\r\n{body}").unwrap();
        }
    });
    port
}

/// Accepts files that begin as rule sets do.
fn kernel(dir: &Path) -> std::path::PathBuf {
    let path = dir.join("kernel");
    std::fs::write(&path, "#!/bin/sh\nfor file; do :; done\ngrep -q '^SRS' \"$file\"\n").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

#[test]
fn downloads_checks_and_uses_files() {
    let dir = tempfile::tempdir().unwrap();
    let (port, kernel, agent) = (serve(), kernel(dir.path()), ureq::Agent::new_with_defaults());
    let remote = |tag: &str, path: &str| json!({ "type": "remote", "tag": tag, "format": "binary", "url": format!("http://127.0.0.1:{port}/{path}") });
    let template = json!({ "route": { "rule_set": [
        remote("a", "good"), remote("b", "bad"), remote("c", "none"), { "type": "inline", "tag": "own", "rules": [] },
    ] } });
    let names: Vec<String> = ["a", "b", "c", "own"].map(String::from).to_vec();
    let sets = list(&template, dir.path());
    assert_eq!(sets.iter().filter(|s| s.is_due(Some(60))).count(), 3);
    assert!(!sets[0].is_due(None));

    assert!(update(&template, dir.path(), &names, &agent, &kernel).unwrap());
    let sets = list(&template, dir.path());
    let error = |i: usize| sets[i].state.error.clone().unwrap_or_default();
    assert!(sets[0].state.updated.is_some() && error(0).is_empty());
    assert!(error(1).contains("不是有效的规则集"), "{}", error(1));
    assert!(error(2).contains("没有找到"), "{}", error(2));
    assert_eq!((sets[1].state.updated, sets[1].state.failures, sets[3].url.as_deref()), (None, 1, None));
    // Neither the new one nor those that just failed are asked for again at once.
    assert!(sets.iter().all(|s| !s.is_due(Some(60))));

    // Only what is good reaches the kernel; the rest stays its own to download.
    let mut config = template.clone();
    use_files(&mut config, dir.path());
    let used = config["route"]["rule_set"].as_array().unwrap();
    let types: Vec<_> = used.iter().map(|s| s["type"].as_str().unwrap()).collect();
    assert_eq!(types, ["local", "remote", "remote", "inline"]);
    assert_eq!(std::fs::read(used[0]["path"].as_str().unwrap()).unwrap(), b"SRS");

    // Asked again, the server has nothing new, and the failures add up.
    assert!(!update(&template, dir.path(), &names, &agent, &kernel).unwrap());
    let sets = list(&template, dir.path());
    assert_eq!((sets[0].state.failures, sets[1].state.failures), (0, 2));
}

#[test]
fn adds_sets_and_removes_those_not_in_use() {
    let mut t = json!({
        "dns": { "rules": [{ "rule_set": ["cn"], "server": "x" }] },
        "route": { "rules": [{ "type": "logical", "rules": [{ "rule_set": "ads", "invert": true }], "action": "reject" }] },
    });
    for (name, url) in [("spotify", ""), ("ads", "https://a.example/ads.json"), ("cn", "http://a.example/cn.srs")] {
        add(&mut t, name, url).unwrap();
    }
    let sets = &t["route"]["rule_set"];
    assert!(sets[0]["url"].as_str().unwrap().ends_with("/geosite/spotify.srs"));
    assert_eq!((&sets[0]["format"], &sets[1]["format"]), (&json!("binary"), &json!("source")));
    for (name, url) in [("", ""), ("a b", ""), ("ads", ""), ("x", "a.example")] {
        assert!(add(&mut t, name, url).is_err(), "{name} {url}");
    }
    assert!(remove(&mut t, "ads").unwrap_err().to_string().contains("1 条规则"));
    assert!(remove(&mut t, "cn").unwrap_err().to_string().contains("DNS"));
    assert!(remove(&mut t, "none").is_err());
    remove(&mut t, "spotify").unwrap();
    assert_eq!(t["route"]["rule_set"].as_array().unwrap().len(), 2);
}
