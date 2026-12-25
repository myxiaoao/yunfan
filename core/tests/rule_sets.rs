//! Downloads from a server of the test's own, with a script in the kernel's place.

use core_lib::rule_sets::{add, add_own, edit, lines, list, remove, set_url, update, use_files};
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
                "/list" => "HTTP/1.1 200 OK\r\nContent-Length: 11\r\n",
                _ => "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n",
            };
            let body = match answer {
                a if a.contains("ETag") => "SRS",
                a if a.contains(": 6") => "<html>",
                a if a.contains(": 11") => "+.b.example",
                _ => "",
            };
            write!(stream, "{answer}Connection: close\r\n\r\n{body}").unwrap();
        }
    });
    port
}

/// Accepts files that begin as rule sets do, or are the kernel's own JSON.
fn kernel(dir: &Path) -> std::path::PathBuf {
    let path = dir.join("kernel");
    std::fs::write(
        &path,
        "#!/bin/sh\nfor file; do [ -f \"$file\" ] && break; done\ngrep -qE '^(SRS|\\{\"version)' \"$file\"\n",
    )
    .unwrap();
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
fn takes_lists_of_others_and_its_own_without_an_ending() {
    let dir = tempfile::tempdir().unwrap();
    let (port, kernel, agent) = (serve(), kernel(dir.path()), ureq::Agent::new_with_defaults());
    let mut template = json!({ "route": {} });
    for path in ["list", "good"] {
        add(&mut template, path, &format!("http://127.0.0.1:{port}/{path}")).unwrap();
    }
    update(&template, dir.path(), &["list".into(), "good".into()], &agent, &kernel).unwrap();
    let mut config = template.clone();
    use_files(&mut config, dir.path());
    let used = &config["route"]["rule_set"];
    assert_eq!((&used[0]["format"], &used[1]["format"]), (&json!("source"), &json!("binary")));
    let text = std::fs::read_to_string(used[0]["path"].as_str().unwrap()).unwrap();
    assert!(text.contains(r#""domain_suffix":["b.example"]"#), "{text}");
    // One that is not there yet has nothing in it, rather than what the kernel cannot read.
    use_files(&mut template, tempfile::tempdir().unwrap().path());
    assert_eq!(template["route"]["rule_set"][0]["type"], "inline");
}

#[test]
fn keeps_what_the_user_writes() {
    let dir = tempfile::tempdir().unwrap();
    // One that somebody wrote in the template, in the kernel's words.
    let mut t = json!({ "route": { "rule_set": [
        { "type": "inline", "tag": "old", "rules": [{ "domain_suffix": ["a.example"], "domain": ["b.example"] }] },
        { "type": "remote", "tag": "far", "url": "https://a.example/x.srs" },
    ] } });
    let text = |t: &serde_json::Value, i: usize| list(t, dir.path())[i].text.clone();
    assert_eq!((text(&t, 0).as_deref(), text(&t, 1)), (Some("+.a.example\nb.example"), None));

    // It comes back as it was written, with its comments.
    let mine = "# work\n\n.c.example\nb.example";
    edit(&mut t, "old", mine).unwrap();
    assert_eq!(
        t["route"]["rule_set"][0]["rules"],
        json!([{ "domain": ["b.example"], "domain_suffix": ["c.example"] }])
    );
    assert_eq!(text(&t, 0).as_deref(), Some(mine));
    let mut whole = t.clone();
    whole["outbounds"] = json!([{ "type": "direct", "tag": "DIRECT" }]);
    let built = core_lib::config::build(&whole, &[], &[]).unwrap().config;
    assert!(built["route"]["rule_set"][0].get("text").is_none());
    // Unless the rules have changed since.
    t["route"]["rule_set"][0]["rules"][0]["domain"] = json!(["d.example"]);
    assert_eq!(text(&t, 0).as_deref(), Some("d.example\n+.c.example"));

    let before = t.clone();
    assert!(edit(&mut t, "old", "a.example\n???").unwrap_err().to_string().contains("第 2 行"));
    for name in ["far", "none"] {
        assert!(edit(&mut t, name, mine).is_err(), "{name}");
    }
    for name in ["", "a b", "old", "far"] {
        assert!(add_own(&mut t, name, mine).is_err(), "{name}");
    }
    assert_eq!(t, before);
    add_own(&mut t, " new ", mine).unwrap();
    assert_eq!((list(&t, dir.path())[2].name.as_str(), text(&t, 2).as_deref()), ("new", Some(mine)));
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
    // The lists of others are marked, and those of a kind nobody else reads are refused.
    let mut other = t.clone();
    add(&mut other, "list", "https://a.example/Ads.list?x=1").unwrap();
    assert_eq!(
        (&other["route"]["rule_set"][3]["list"], &other["route"]["rule_set"][3]["format"]),
        (&json!(true), &json!("source"))
    );
    assert!(add(&mut other, "mrs", "https://a.example/x.mrs").unwrap_err().to_string().contains("mihomo"));
    let sets = &t["route"]["rule_set"];
    assert!(sets[0].get("list").is_none());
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

#[test]
fn takes_another_address_and_keeps_its_rules() {
    let mut t = json!({ "route": { "rules": [{ "rule_set": ["a"], "action": "reject" }], "rule_set": [
        { "type": "remote", "tag": "a", "url": "https://a.example/a.srs", "format": "binary", "download_detour": "X" },
        { "type": "inline", "tag": "own", "rules": [] },
    ] } });
    let rules = t["route"]["rules"].clone();
    set_url(&mut t, "a", " https://b.example/a@cn.list ").unwrap();
    let set = &t["route"]["rule_set"][0];
    assert_eq!((&set["url"], &set["format"]), (&json!("https://b.example/a@cn.list"), &json!("source")));
    assert_eq!((&set["list"], &set["download_detour"]), (&json!(true), &json!("X")));
    set_url(&mut t, "a", "https://b.example/a.srs").unwrap();
    assert!(t["route"]["rule_set"][0].get("list").is_none());
    assert_eq!(t["route"]["rules"], rules);
    for (name, url) in
        [("a", ""), ("a", "b.example"), ("own", "https://b.example/a.srs"), ("none", "https://b.example")]
    {
        assert!(set_url(&mut t, name, url).is_err(), "{name} {url}");
    }
}

#[test]
fn makes_a_set_of_many_values() {
    let values = ["https://a.example/x".to_owned(), "b.example".to_owned()];
    assert_eq!(lines("domain_suffix", &values).unwrap(), "+.a.example\n+.b.example");
    let mut t = json!({ "route": {} });
    add_own(&mut t, "ports", &lines("port", &["443".into(), "8000-9000".into()]).unwrap()).unwrap();
    assert_eq!(t["route"]["rule_set"][0]["rules"], json!([{ "port": [443], "port_range": ["8000:9000"] }]));
    assert!(lines("process_name", &values).is_err());
}
