use core_lib::backup::Backup;
use core_lib::update::Ways;
use core_lib::webdav::Place;
use serde_json::json;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

type Files = Arc<Mutex<BTreeMap<String, Vec<u8>>>>;

/// As much of a server as it takes, with the user `u` and the password `p`. The folder is not there at first.
fn server() -> (String, Files) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/dav/yunfan", listener.local_addr().unwrap());
    let files = Files::default();
    let all = files.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream);
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 {
                    break;
                }
                let mut parts = line.split(' ').map(str::to_owned);
                let (way, path) = (parts.next().unwrap(), parts.next().unwrap());
                let (mut size, mut is_known, mut deep) = (0, false, false);
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    let line = line.trim().to_lowercase();
                    match line.split_once(": ") {
                        Some(("content-length", n)) => size = n.parse().unwrap(),
                        Some(("authorization", who)) => is_known = who == "basic dtpw",
                        Some(("depth", d)) => deep = d == "1",
                        None if line.is_empty() => break,
                        _ => {}
                    }
                }
                let mut body = vec![0; size];
                reader.read_exact(&mut body).unwrap();
                let mut files = all.lock().unwrap();
                let (status, answer) = match way.as_str() {
                    _ if !is_known => (401, vec![]),
                    "PROPFIND" if !files.contains_key(&path) => (404, vec![]),
                    "PROPFIND" => {
                        let href = |p: &String| format!("<D:response><D:href>{p}</D:href></D:response>");
                        let shown = files.keys().filter(|p| deep || **p == path).map(href).collect::<String>();
                        (207, format!("<D:multistatus xmlns:D=\"DAV:\">{shown}</D:multistatus>").into_bytes())
                    }
                    "MKCOL" | "PUT" => (201, files.insert(path, body).map(|_| vec![]).unwrap_or_default()),
                    "GET" => files.get(&path).map_or((404, vec![]), |file| (200, file.clone())),
                    _ => (204, files.remove(&path).map(|_| vec![]).unwrap_or_default()),
                };
                let head = format!("HTTP/1.1 {status} X\r\nContent-Length: {}\r\n\r\n", answer.len());
                reader.get_mut().write_all(&[head.into_bytes(), answer].concat()).unwrap();
            }
        }
    });
    (url, files)
}

fn backup(target: &str) -> Backup {
    let template = json!({ "outbounds": [], "route": { "final": target } });
    Backup { template, subscriptions: vec![], settings: None }
}

fn there_and_back(url: &str) {
    let ways = Ways::default();
    let mut place = Place::default().changed(url, "u", "p", "secret", Some(24)).unwrap();
    for i in 0..12 {
        place.put(&backup(&format!("X{i}")), &ways, false).unwrap();
    }
    // Another Mac in the same folder keeps its own.
    let mut other = Place::default().changed(url, "u", "p", "secret", None).unwrap();
    other.put(&backup("Y"), &ways, false).unwrap();
    let copies = place.copies(&ways).unwrap();
    assert_eq!((copies.len(), copies.iter().filter(|c| c.own).count()), (11, 10));
    assert!(copies.windows(2).all(|two| two[0].time >= two[1].time));
    let last = copies.iter().find(|c| c.own).unwrap();
    assert_eq!(place.get(&last.name, &ways).unwrap().template["route"]["final"], "X11");
    assert!(place.get("../settings.json", &ways).is_err());
    // The same again takes no room, unless it is asked for.
    place.put(&backup("X11"), &ways, true).unwrap();
    assert_eq!(place.copies(&ways).unwrap(), copies);
    // It is sent again when somebody took it away there.
    let mut gone = place.clone();
    // The server here has time for one connection only, which ends with this.
    {
        let agent = ureq::Agent::new_with_defaults();
        let request = agent.delete(format!("{}{}", place.url, last.name));
        request.header("Authorization", "Basic dTpw").call().unwrap();
    }
    gone.put(&backup("X11"), &ways, true).unwrap();
    assert_eq!(gone.copies(&ways).unwrap().iter().filter(|c| c.own).count(), 10);
    let wrong = Place::default().changed(url, "u", "other", "secret", None).unwrap();
    assert_eq!(wrong.copies(&ways).unwrap_err().to_string(), "用户名或密码不对");
}

#[test]
fn keeps_backups_on_a_server() {
    let (url, files) = server();
    there_and_back(&url);
    // Nothing there can be read without the password.
    let files = files.lock().unwrap();
    assert!(files.values().all(|file| !String::from_utf8_lossy(file).contains("outbounds")));
    assert!(files.values().any(|file| String::from_utf8_lossy(file).contains("yunfan_locked")));
}

/// Needs a server with the user `u` and the password `p`: `WEBDAV=http://127.0.0.1:8080/dav/a cargo test -- --ignored`.
#[test]
#[ignore]
fn works_with_a_real_server() {
    there_and_back(&std::env::var("WEBDAV").expect("WEBDAV"));
}

#[test]
fn keeps_the_new_one_when_the_clock_was_put_back() {
    let (url, files) = server();
    let mut place = Place::default().changed(&url, "u", "p", "secret", Some(24)).unwrap();
    place.put(&backup("A"), &Ways::default(), false).unwrap();
    let name = place.copies(&Ways::default()).unwrap().remove(0).name;
    let (id, _) = name.rsplit_once('-').unwrap();
    for later in 0..10 {
        files.lock().unwrap().insert(format!("/dav/yunfan/{id}-990000000000{later}.json"), vec![]);
    }
    place.put(&backup("B"), &Ways::default(), false).unwrap();
    let copies = place.copies(&Ways::default()).unwrap();
    assert_eq!(copies.len(), 10);
    assert_eq!(place.get(&copies[9].name, &Ways::default()).unwrap().template["route"]["final"], "B");
}

#[test]
fn takes_only_what_the_password_opens() {
    let (url, files) = server();
    let mut place = Place::default().changed(&url, "u", "p", "secret", Some(24)).unwrap();
    place.put(&backup("A"), &Ways::default(), false).unwrap();
    let copies = place.copies(&Ways::default()).unwrap();
    // Whoever can write there could put their own rules in the place of the user's.
    let foreign = "yunfan-0a1b2c3d-9900000000000.json";
    files.lock().unwrap().insert(format!("/dav/yunfan/{foreign}"), serde_json::to_vec(&backup("X")).unwrap());
    let why = |place: &Place, name: &str| format!("{:#}", place.get(name, &Ways::default()).unwrap_err());
    assert_eq!(why(&place, foreign), "这个文件没有加密，不是云帆上传的备份");
    // One from before the password was another.
    let later = place.changed(&url, "u", "", "other", None).unwrap();
    assert!(why(&later, &copies[0].name).starts_with("打不开这个备份。改过备份密码的话"));
    // Forgotten and set up again, this Mac still knows its own.
    let again = later.forgotten();
    assert!(!again.is_set() && again.password.is_empty() && again.lock.is_empty());
    let again = again.changed(&url, "u", "p", "secret", None).unwrap();
    assert!(again.copies(&Ways::default()).unwrap().iter().any(|copy| copy.own));
}

#[test]
fn learns_what_came_of_a_try() {
    let new = |hours, password: &str| {
        Place::default().changed("https://dav.example.com/a", "u", password, "l", Some(hours)).unwrap()
    };
    let mut sent = new(24, "p");
    sent.note(&Ok(()));
    // The user changed how often meanwhile, or the password.
    let mut place = new(1, "p");
    place.learn(sent.clone());
    assert_eq!((place.hours, place.done), (Some(1), sent.done));
    let mut place = new(24, "other");
    place.learn(sent);
    assert_eq!((place.password.as_str(), place.done), ("other", None));
}

#[test]
fn takes_care_of_the_password() {
    let new = |url: &str| Place::default().changed(url, "u", "p", "l", None);
    assert_eq!(new("https://dav.example.com/a?x=1").unwrap().url, "https://dav.example.com/a/");
    assert!(new("http://192.168.1.2/a").is_ok() && new("http://nas.local/a").is_ok());
    for url in ["http://dav.example.com/", "http://203.0.113.1/", "https://u:p@dav.example.com/", "ftp://a.example", ""]
    {
        assert!(new(url).is_err(), "{url}");
    }
    let place = new("https://dav.example.com/a").unwrap();
    // It stays for the same place, and nobody else gets it.
    assert_eq!(place.changed("https://dav.example.com/a/", "u", "", "", Some(1)).unwrap().password, "p");
    assert!(place.changed("https://other.example.com/a", "u", "", "", None).is_err());
    assert!(Place::default().changed("https://dav.example.com/a", "u", "p", "", None).is_err());
}

#[test]
fn knows_when_the_next_is_due() {
    let mut place = Place::default();
    assert!(!place.is_due(1_000_000));
    place = place.changed("https://dav.example.com/a", "u", "p", "l", Some(24)).unwrap();
    let now = core_lib::subscription::now();
    assert!(place.is_due(now));
    place.note(&Err(anyhow::anyhow!("x")));
    assert!(!place.is_due(now + 60) && place.is_due(now + 3700));
    assert_eq!((place.error.as_deref(), place.failures), (Some("x"), 1));
    place.note(&Ok(()));
    assert!(!place.is_due(now + 3700) && place.is_due(now + 25 * 3600));
    assert_eq!((place.error.clone(), place.failures), (None, 0));
    place.hours = None;
    assert!(!place.is_due(now + 25 * 3600));
}
