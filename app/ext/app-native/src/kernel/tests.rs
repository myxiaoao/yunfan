use super::*;
use core_lib::rule_sets;
use serde_json::json;

/// A folder with the mock kernel in it. Not by `SING_BOX`, which other tests that run meanwhile would read.
fn with_mock_kernel() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let mock = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/mock-kernel.py");
    std::os::unix::fs::symlink(mock, dir.path().join("sing-box")).unwrap();
    dir
}

/// Runs the mock kernel: start, read connections, end by itself, start again, stop.
#[test]
fn from_start_to_stop() {
    let dir = with_mock_kernel();
    assert!(poll(dir.path(), false).is_err());
    // Read once, before the first start.
    let found = json!({ "ip": "203.0.113.1", "country": "JP", "services": {}, "at": 1 });
    let found = HashMap::from([("A / n".to_owned(), serde_json::from_value(found).unwrap())]);
    core_lib::services::save(dir.path(), &found).unwrap();
    start(dir.path()).unwrap();
    assert_eq!(poll(dir.path(), false).unwrap().unwrap().connections.len(), 3);
    assert!(poll(dir.path(), true).unwrap().is_none());
    // An update that stops it is not taken for a crash.
    replacing(|| {
        stop();
        assert!(poll(dir.path(), false).unwrap().is_none());
        start(dir.path()).unwrap();
    });
    assert!(poll(dir.path(), false).unwrap().is_some());
    // Nor does one that ends in a panic leave the app without eyes for a real one.
    std::thread::spawn(|| replacing(|| panic!("as meant"))).join().unwrap_err();
    assert!(poll(dir.path(), false).unwrap().is_some());
    assert!(memory().unwrap().1.is_some());

    // A long sleep closes all connections, once, and a short one none.
    let resets = || std::fs::read_to_string(dir.path().join("resets")).unwrap_or_default().len();
    let sleep = |time| {
        let mut guard = kernel();
        let running = guard.as_mut().unwrap();
        running.wake(running.slept + time);
    };
    sleep(LONG_SLEEP / 2);
    sleep(LONG_SLEEP / 2);
    assert_eq!(resets(), 0);
    sleep(LONG_SLEEP);
    sleep(Duration::ZERO);
    assert_eq!(resets(), 1);

    // Only a changed config reaches the kernel.
    let reloads = || std::fs::read_to_string(dir.path().join("reloads")).unwrap_or_default().len();
    apply(dir.path()).unwrap();
    assert_eq!(reloads(), 0);
    let mut store = Store::default();
    store.add("A", "https://a.example").unwrap().nodes = core_lib::parse::parse("trojan://p@a.example:443#n").unwrap();
    store.save(&dir.path().join(STORE_FILE)).unwrap();
    apply(dir.path()).unwrap();
    assert_eq!(reloads(), 1);

    // Answers of the DNS server before are no good once there is another one.
    let forgets = || std::fs::read_to_string(dir.path().join("forgets")).unwrap_or_default().len();
    assert_eq!(forgets(), 0);
    let server = |address: &str| {
        let address = json!(address);
        let put = |t: &mut Value| {
            t["dns"]["servers"][0]["server"] = address;
            Ok(())
        };
        crate::rules::change(dir.path(), put).unwrap();
        std::fs::remove_file(dir.path().join("reloads")).unwrap();
    };
    let backups = dir.path().join("backups");
    server("203.0.113.5");
    server("223.5.5.5");
    assert_eq!(forgets(), 2);
    std::fs::remove_dir_all(backups).unwrap();
    std::fs::write(dir.path().join("reloads"), ".").unwrap();

    // A change keeps a backup, and going back to that one keeps another.
    let target = || rules::list(&load_template(dir.path()).unwrap()).pop().unwrap().target;
    crate::rules::change(dir.path(), |t| rules::set_target(t, "final", "DIRECT")).unwrap();
    assert_eq!((target().as_str(), reloads()), ("DIRECT", 2));
    // The way most traffic takes follows. Global mode still means the nodes.
    assert_eq!((main_way("rule").as_str(), main_way("global").as_str()), ("DIRECT", "PROXY"));
    let entry = &core_lib::backup::list(dir.path())[0];
    assert_eq!(entry.subscriptions, 1);
    let mut backup = core_lib::backup::load(dir.path(), entry.time).unwrap();
    crate::rules::restore(dir.path(), &backup).unwrap();
    assert_eq!((target().as_str(), reloads()), ("PROXY", 3));
    assert_eq!((main_way("rule").as_str(), main_way("direct").as_str()), ("PROXY", "DIRECT"));
    assert_eq!(core_lib::backup::list(dir.path()).len(), 2);
    // One that does not work changes nothing.
    backup.template["outbounds"] = json!([{ "tag": "X", "type": "selector", "nodes": { "filter": "(" } }]);
    backup.subscriptions.clear();
    assert!(crate::rules::restore(dir.path(), &backup).is_err());
    assert_eq!(target(), "PROXY");
    assert_eq!(crate::subscriptions::load(dir.path()).unwrap().len(), 1);

    // A config the kernel refuses, or ends over, leaves everything as it was.
    let id = || kernel().as_ref().map(|r| r.id);
    let config = || std::fs::read_to_string(dir.path().join(CONFIG_FILE)).unwrap();
    let (first, before, template) = (id(), config(), load_template(dir.path()).unwrap());
    for (wish, stays) in [("refuse", true), ("end", false)] {
        let wrong = crate::rules::change(dir.path(), |t| {
            t["mock"] = json!(wish);
            rules::set_target(t, "final", "DIRECT")
        });
        assert!(wrong.unwrap_err().to_string().contains("mock"));
        assert_eq!((load_template(dir.path()).unwrap(), config() == before), (template.clone(), true));
        assert_eq!((main_way("rule").as_str(), id() == first), ("PROXY", stays));
        assert!(poll(dir.path(), false).unwrap().is_some());
        // The next change finds it in order.
        crate::rules::change(dir.path(), |t| rules::set_target(t, "final", "DIRECT")).unwrap();
        assert_eq!(main_way("rule"), "DIRECT");
        crate::rules::change(dir.path(), |t| rules::set_target(t, "final", "PROXY")).unwrap();
    }
    // Another way for the rest takes a new config, and a word about a rule does not.
    let closes = |f: &dyn Fn(&mut Value) -> anyhow::Result<()>| {
        let mut wanted = load_template(dir.path()).unwrap();
        f(&mut wanted).unwrap();
        closes_connections(dir.path(), &wanted).unwrap()
    };
    assert!(closes(&|t| rules::set_target(t, "final", "DIRECT")));
    assert!(!closes(&|t| rules::add(t, "domain", "a.example", "DIRECT", "", "")));
    // A rule that ended does not count, before it is taken out too.
    let passed = |t: &mut Value| rules::add_until(t, "domain", "old.example", "REJECT", "", now() - 1);
    crate::rules::change(dir.path(), passed).unwrap();
    assert!(!active().slots.contains("old.example"));
    poll(dir.path(), false).unwrap();
    std::thread::sleep(Duration::from_millis(500));
    assert!(!load_template(dir.path()).unwrap().to_string().contains("old.example"));
    // A rule whose set is gone does not come back.
    crate::rules::change(dir.path(), |t| rule_sets::add_own(t, "mine", "+.d.example")).unwrap();
    crate::rules::change(dir.path(), |t| rules::add(t, "rule_set", "mine", "DIRECT", "", "")).unwrap();
    let key = rules::list(&load_template(dir.path()).unwrap())[0].key.clone();
    let mut removed = String::new();
    crate::rules::change(dir.path(), |t| rules::remove(t, &key).map(|what| removed = what)).unwrap();
    crate::rules::change(dir.path(), |t| rule_sets::remove(t, "mine")).unwrap();
    let back = crate::rules::change(dir.path(), |t| rules::put_back(t, &removed));
    assert!(back.unwrap_err().to_string().contains("没有这个规则集"));
    assert!(poll(dir.path(), false).unwrap().is_some());
    // Nor do nodes stay that the kernel does not go on with.
    let worse = crate::subscriptions::put_to_use(dir.path(), || {
        std::fs::write(dir.path().join(TEMPLATE_FILE), {
            let mut t = template.clone();
            t["mock"] = json!("refuse");
            t.to_string()
        })?;
        let add = |s: &mut Store| s.add_manual("B", "trojan://p@b.example:443#m");
        let ids = crate::subscriptions::change_some(dir.path(), add)?;
        // What the user does to another one meanwhile is not taken back.
        crate::subscriptions::change(dir.path(), |s| s.add_manual("C", "ssr://x\ntrojan://p@c.example:443#m"))?;
        Ok(ids)
    });
    let names = |dir: &Path| crate::subscriptions::load(dir).unwrap().into_iter().map(|s| s.name).collect::<Vec<_>>();
    assert!(worse.is_err() && names(dir.path()) == ["A", "C"]);
    crate::subscriptions::change(dir.path(), |s| {
        s.subscriptions.pop();
        Ok(())
    })
    .unwrap();
    // A node with the name of another, in its place, is not that one.
    let known = probe().unwrap();
    assert!(known.is_current() && known.has("A / n") && known.quality(dir.path(), "none").unwrap().is_none());
    // So no test of it gives a result.
    let known = known.outdated();
    assert!(known.quality(dir.path(), "none").is_err() && known.speed("none").is_err());
    known.delays(dir.path(), |_| true, |node, _| panic!("{node}")).unwrap();
    assert_eq!(delay_of(&[], "A / n"), None);
    std::fs::write(dir.path().join(TEMPLATE_FILE), template.to_string()).unwrap();

    let groups = api().unwrap().groups().unwrap();
    assert_eq!((groups[0].name.as_str(), groups[0].now.as_str()), ("PROXY", "自动选择"));
    assert_eq!(node_behind(&groups, "PROXY"), "A / n");
    api().unwrap().select("PROXY", "A / n").unwrap();
    let groups = api().unwrap().groups().unwrap();
    assert_eq!(groups[0].now, "A / n");
    assert_eq!(delay_of(&groups, "A / n"), None);
    assert_eq!(api().unwrap().mode().unwrap(), "rule");
    api().unwrap().set_mode("global").unwrap();
    assert_eq!(api().unwrap().mode().unwrap(), "global");

    // Other programs may do what the user allows, and no more.
    crate::agent::listen(dir.path()).unwrap();
    let ask = |tool: &str, arguments| core_lib::agent::ask(dir.path(), tool, arguments);
    assert!(ask("status", json!({})).is_err());
    crate::settings::change(dir.path(), |s| s.agent = core_lib::agent::Access::Read).unwrap();
    let status = ask("status", json!({})).unwrap();
    assert_eq!((&status["node"], &status["mode"]), (&json!("A / n"), &json!("global")));
    let choice = json!({ "group": "PROXY", "member": "DIRECT" });
    assert!(ask("select", choice.clone()).is_err());
    // Nor do they learn a password.
    let port = core_lib::ports::Port {
        port: 7999,
        outbound: "PROXY".into(),
        rules: vec![],
        note: String::new(),
        login: Some(core_lib::lan::Login { user: "tv".into(), password: "secret".into() }),
        limit: Default::default(),
        to: None,
        inner: None,
    };
    crate::rules::change(dir.path(), |t| core_lib::ports::save(t, None, &port)).unwrap();
    let told = ask("status", json!({})).unwrap();
    assert!(told["ports"][0]["needs_password"] == true && !told.to_string().contains("secret"));
    crate::rules::change(dir.path(), |t| core_lib::ports::remove(t, 7999)).unwrap();
    crate::settings::change(dir.path(), |s| s.agent = core_lib::agent::Access::Control).unwrap();
    // A look at a change makes none, and says what the change then does.
    let dry = ask("select", json!({ "group": "PROXY", "member": "DIRECT", "dry_run": true })).unwrap();
    assert_eq!((&dry["from"], &dry["changed"], dry["done"].is_null()), (&json!("A / n"), &json!(true), true));
    assert_eq!(
        (dry["closes_connections"].as_u64(), ask("status", json!({})).unwrap()["node"].as_str()),
        (Some(3), Some("A / n"))
    );
    let rule = |dry: bool| json!({ "kind": "domain", "value": "a.example", "target": "DIRECT", "dry_run": dry });
    let before = load_template(dir.path()).unwrap();
    assert_eq!(ask("add_rule", rule(true)).unwrap()["replaces"], Value::Null);
    assert_eq!(load_template(dir.path()).unwrap(), before);
    ask("add_rule", rule(false)).unwrap();
    let again = ask("add_rule", rule(false)).unwrap();
    assert_eq!((&again["replaces"], &again["changed"]), (&json!("DIRECT"), &json!(false)));
    assert_eq!(ask("set_mode", json!({ "mode": "global", "dry_run": true })).unwrap()["changed"], false);
    assert_eq!(crate::agent::done().len(), 1);
    ask("select", choice).unwrap();
    assert_eq!(ask("status", json!({})).unwrap()["node"], "DIRECT");
    assert!(ask("select", json!({ "group": "PROXY", "member": "none" })).is_err());
    ask("select", json!({ "group": "PROXY", "member": "A / n" })).unwrap();
    assert!(ask("add_rule", json!({ "kind": "domain", "value": "a.example", "target": "none" })).is_err());
    assert_eq!(crate::agent::done().len(), 2);

    // Changes of the rules wait for the user, and can be taken back.
    let listed = ask("rules", json!({ "search": "a.example" })).unwrap();
    let rule = &listed["rules"][0];
    assert_eq!((&rule["kind"], &rule["value"]), (&json!("domain"), &json!("a.example")));
    let edit = |note: &str| json!({ "reason": "r", "changes": [{ "op": "note", "id": rule["id"], "note": note }] });
    let note = || rules::list(&load_template(dir.path()).unwrap())[0].note.clone();
    ask("edit_rules", edit("one")).unwrap();
    let (first, ..) = crate::agent::waiting().unwrap();
    ask("edit_rules", edit("two")).unwrap();
    assert!(crate::agent::decide(dir.path(), first, true).is_err());
    let (second, ..) = crate::agent::waiting().unwrap();
    assert_eq!((ask("proposal", json!({})).unwrap()["state"].as_str(), note()), (Some("waiting"), String::new()));
    crate::agent::decide(dir.path(), second, true).unwrap();
    assert_eq!((ask("proposal", json!({})).unwrap()["state"].as_str(), note()), (Some("applied"), "two".into()));
    assert!(crate::agent::waiting().is_none() && crate::agent::decide(dir.path(), second, true).is_err());
    crate::agent::undo(dir.path()).unwrap();
    assert!(note().is_empty() && crate::agent::undo(dir.path()).is_err());
    crate::agent::done();
    // What the user visits is allowed apart.
    assert!(ask("usage", json!({})).is_err());
    crate::settings::change(dir.path(), |s| s.agent_usage = true).unwrap();
    assert!(ask("usage", json!({})).unwrap()["uses"].is_array());
    // To look at a change needs no right to make it.
    crate::settings::change(dir.path(), |s| s.agent = core_lib::agent::Access::Read).unwrap();
    let mut dry = edit("three");
    assert!(ask("edit_rules", dry.clone()).is_err());
    dry["dry_run"] = json!(true);
    assert_eq!(ask("edit_rules", dry).unwrap()["closes_connections"], false);
    crate::settings::change(dir.path(), |s| s.agent = core_lib::agent::Access::Control).unwrap();

    // A network has its own mode and way, and leaving it brings back what there was.
    let at = |router: &str, mode: &str, outbound: &str| core_lib::networks::Network {
        router: router.into(),
        name: router.into(),
        mode: mode.into(),
        outbound: outbound.into(),
    };
    let now = || {
        let groups = api().unwrap().groups().unwrap();
        (api().unwrap().mode().unwrap(), groups[0].now.clone())
    };
    let choice = |mode: &str, member: &str| (mode.to_owned(), member.to_owned());
    assert_eq!(now(), choice("global", "A / n"));
    for network in [at("office", "direct", "DIRECT"), at("home", "rule", "")] {
        crate::rules::change(dir.path(), |t| core_lib::networks::save(t, &network)).unwrap();
    }
    crate::networks::enter(dir.path(), "office");
    assert_eq!(now(), choice("direct", "DIRECT"));
    crate::networks::enter(dir.path(), "home");
    assert_eq!(now(), choice("rule", "A / n"));
    // What the user chose there stays, and the rest goes back.
    crate::networks::enter(dir.path(), "office");
    api().unwrap().set_mode("rule").unwrap();
    crate::networks::enter(dir.path(), "elsewhere");
    assert_eq!(now(), choice("rule", "A / n"));
    crate::networks::enter(dir.path(), "elsewhere");
    assert_eq!(now(), choice("rule", "A / n"));
    api().unwrap().set_mode("global").unwrap();

    // A group's new name keeps what it uses.
    let mut group = core_lib::groups::list(&load_template(dir.path()).unwrap()).remove(0);
    group.name = "P".into();
    crate::groups::save(dir.path(), Some("PROXY"), &group).unwrap();
    let after = api().unwrap().groups().unwrap();
    assert_eq!((after[0].name.as_str(), after[0].now.as_str()), ("P", "A / n"));
    // A network still changes it.
    crate::networks::enter(dir.path(), "office");
    assert_eq!(api().unwrap().groups().unwrap()[0].now, "DIRECT");
    // One that does not show its router is none of the user's, and so that one is left.
    crate::networks::enter(dir.path(), "");
    assert_eq!(api().unwrap().groups().unwrap()[0].now, "A / n");
    group.name = "PROXY".into();
    crate::groups::save(dir.path(), Some("P"), &group).unwrap();

    // The settings go with a backup, but for those that need more than a file.
    crate::settings::change(dir.path(), |s| (s.font, s.tun) = ("Menlo".into(), true)).unwrap();
    let kept = crate::backups::current(dir.path()).unwrap();
    crate::settings::change(dir.path(), |s| (s.font, s.tun) = (String::new(), false)).unwrap();
    crate::rules::restore(dir.path(), &kept).unwrap();
    let settings = settings::load(dir.path()).unwrap();
    assert_eq!((settings.font.as_str(), settings.tun), ("Menlo", false));

    follows_a_renamed_subscription(dir.path(), &store.subscriptions[0].id);
    keeps_choices_by_other_names(dir.path(), &store.subscriptions[0].id);
    counts_on_after_a_refusal(dir.path());

    // The mock has no inbounds: the node does not answer, and DIRECT is no node.
    test(dir.path(), Some("PROXY")).unwrap();
    assert_eq!(delay_of(&groups, "A / n"), Some(0));
    assert_eq!(delay_of(&groups, "PROXY"), Some(0));
    assert_eq!(delay_of(&groups, "DIRECT"), None);
    assert!(!answers(dir.path(), "A / n").unwrap());
    // Those of a backup that counts them in another way are no good any more.
    let mut kept = crate::backups::current(dir.path()).unwrap();
    kept.settings.as_mut().unwrap()["delay_connects"] = json!(true);
    crate::rules::restore(dir.path(), &kept).unwrap();
    assert_eq!(delay_of(&groups, "A / n"), None);

    terminate();
    // A change that goes on meanwhile starts no other.
    assert!(!is_wanted());
    let deadline = Instant::now() + Duration::from_secs(5);
    while poll(dir.path(), false).is_ok() {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(20));
    }
    start(dir.path()).unwrap();
    stop();
    assert!(poll(dir.path(), false).is_err());
    // What changes meanwhile is looked at, but the config stays that of the last kernel: the next one tells by it
    // that its cache has answers of another server.
    let (before, had) = (config(), forgets());
    crate::rules::change(dir.path(), |t| {
        t["dns"]["servers"][0]["server"] = json!("203.0.113.6");
        Ok(())
    })
    .unwrap();
    // So another kernel is asked about the change, and not about that config.
    let other = dir.path().join("other");
    let script =
        "#!/bin/sh\n[ \"$1\" != check ] || ! grep -q \"$REFUSED\" \"$4\" || { echo FATAL mock >&2; exit 1; }\n";
    let refuses = |what: &str| {
        std::fs::write(&other, script.replace("$REFUSED", what)).unwrap();
        std::fs::set_permissions(&other, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        refusal(dir.path(), &other).unwrap().is_some()
    };
    assert!(refuses("203.0.113.6") && !refuses("nothing.invalid"));
    assert!(config() == before && !dir.path().join("config.check.json").exists());
    ASKS_OTHERS.store(false, Ordering::Relaxed);
    start(dir.path()).unwrap();
    assert_eq!(forgets(), had + 1);
    stop();
    goes_back_to_a_backup_over_broken_files();
    changes_without_a_kernel();
}

/// A part of the test above. All that knows a subscription by its name follows it, or nothing does.
fn follows_a_renamed_subscription(dir: &Path, id: &str) {
    crate::rules::change(dir, |t| {
        let pool = json!({ "type": "selector", "tag": "Pool", "nodes": { "subscriptions": ["A"] } });
        t["outbounds"].as_array_mut().unwrap().push(pool);
        Ok(())
    })
    .unwrap();
    // What was learned of the address, which another one takes away.
    crate::subscriptions::change(dir, |store| {
        store.add_manual("C", "trojan://p@c.example:443#m")?;
        store.add_chain("both", "A / n", "C / m")?;
        store.subscriptions[0].used_before = vec![(1, 2)];
        Ok(())
    })
    .unwrap();
    apply(dir).unwrap();
    let known = || {
        let store = json!(crate::subscriptions::load(dir).unwrap());
        let exits: Vec<String> = crate::services::found(dir).into_keys().collect();
        let now = api().unwrap().groups().unwrap()[0].now.clone();
        (store, load_template(dir).unwrap(), exits, now)
    };
    let before = known();
    assert_eq!(before.3, "A / n");
    for wish in ["refuse", "end"] {
        let mut template = load_template(dir).unwrap();
        template["mock"] = json!(wish);
        std::fs::write(dir.join(TEMPLATE_FILE), template.to_string()).unwrap();
        assert!(
            crate::subscriptions::edit(dir, id, "B", Some("https://b.example"))
                .unwrap_err()
                .to_string()
                .contains("mock")
        );
        template.as_object_mut().unwrap().remove("mock");
        std::fs::write(dir.join(TEMPLATE_FILE), template.to_string()).unwrap();
        let after = known();
        assert_eq!((&after.0, &after.1, &after.2), (&before.0, &before.1, &before.2), "{wish}");
    }
    api().unwrap().select("PROXY", "A / n").unwrap();
    crate::subscriptions::edit(dir, id, "B", None).unwrap();
    let (store, template, exits, now) = known();
    assert!(!store.to_string().contains("A / n") && template["outbounds"].to_string().contains(r#"["B"]"#));
    assert_eq!((exits, now.as_str()), (vec!["B / n".to_owned()], "B / n"));
    crate::subscriptions::edit(dir, id, "A", None).unwrap();
    let after = known();
    assert_eq!((after.0, after.1, after.3), (before.0, before.1, before.3));
}

/// A part of the test above. What was chosen stays, also with new names and while no kernel can be asked.
fn keeps_choices_by_other_names(dir: &Path, id: &str) {
    let now = || super::groups().unwrap()[0].now.clone();
    api().unwrap().select("PROXY", "A / n").unwrap();
    assert_eq!(now(), "A / n");
    poll(dir, false).unwrap();
    halt();
    crate::subscriptions::edit(dir, id, "B", None).unwrap();
    crate::subscriptions::edit(dir, id, "D", None).unwrap();
    start(dir).unwrap();
    assert_eq!(now(), "D / n");
    // Only once: from then on it is the kernel's to remember.
    assert!(choices::waiting(dir).is_empty());
    crate::subscriptions::edit(dir, id, "A", None).unwrap();

    // Leaving a network brings back the node from before, whatever it is called by then.
    let office = core_lib::networks::Network {
        router: "work".into(),
        name: "work".into(),
        mode: String::new(),
        outbound: "C / m".into(),
    };
    crate::rules::change(dir, |t| core_lib::networks::save(t, &office)).unwrap();
    crate::networks::enter(dir, "work");
    assert_eq!(now(), "C / m");
    crate::subscriptions::edit(dir, id, "B", None).unwrap();
    crate::networks::enter(dir, "work");
    assert_eq!(now(), "C / m");
    crate::networks::enter(dir, "away");
    assert_eq!(now(), "B / n");
    crate::subscriptions::edit(dir, id, "A", None).unwrap();
    crate::rules::change(dir, |t| core_lib::networks::remove(t, "work")).unwrap();
}

/// A part of the test above. The kernel counts on when it refuses a config, and so does the app.
fn counts_on_after_a_refusal(dir: &Path) {
    assert!(poll(dir, false).unwrap().unwrap().download_total > 0);
    let refused = crate::rules::change(dir, |t| {
        t["mock"] = json!("refuse");
        rules::set_target(t, "final", "DIRECT")
    });
    assert!(refused.is_err());
    let next = poll(dir, false).unwrap().unwrap();
    assert!(next.moved.1 < next.download_total);
}

/// A part of the test above: a kernel that runs would take these for its own.
fn goes_back_to_a_backup_over_broken_files() {
    let dir = with_mock_kernel();
    let dir = dir.path();
    let mut kept = crate::backups::current(dir).unwrap();
    kept.template["route"]["final"] = json!("DIRECT");
    for broken in [vec![TEMPLATE_FILE], vec![STORE_FILE, settings::FILE]] {
        broken.iter().for_each(|name| std::fs::write(dir.join(name), "{").unwrap());
        // One that is no good leaves them for a person to look at.
        let mut wrong = kept.clone();
        wrong.settings = Some(json!({ "font": 1 }));
        assert!(crate::rules::restore(dir, &wrong).is_err());
        assert!(broken.iter().all(|name| std::fs::read(dir.join(name)).unwrap() == b"{"));
        crate::rules::restore(dir, &kept).unwrap();
        assert_eq!(load_template(dir).unwrap()["route"]["final"], "DIRECT");
        assert!(settings::load(dir).is_ok() && crate::subscriptions::load(dir).is_ok());
    }
    let aside =
        std::fs::read_dir(dir).unwrap().flatten().filter(|f| f.file_name().to_string_lossy().contains("broken"));
    assert_eq!(aside.count(), 3);
}

/// A part of the test above, for the same reason. On a new Mac a backup can come before the kernel.
fn changes_without_a_kernel() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    if binary(dir).exists() {
        return;
    }
    crate::rules::change(dir, |t| rules::add(t, "domain", "a.example", "DIRECT", "", "")).unwrap();
    let mut kept = crate::backups::current(dir).unwrap();
    crate::rules::change(dir, |t| rules::add(t, "domain", "b.example", "DIRECT", "", "")).unwrap();
    crate::rules::restore(dir, &kept).unwrap();
    assert_eq!(load_template(dir).unwrap(), kept.template);
    // What can be told without one still is.
    rules::add(&mut kept.template, "rule_set", "cn", "DIRECT", "", "").unwrap();
    kept.template["route"]["rule_set"] = json!([]);
    assert!(format!("{:#}", crate::rules::restore(dir, &kept).unwrap_err()).contains("没有这个规则集"));
}

#[test]
fn names_the_program_at_a_port() {
    let own = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = own.local_addr().unwrap().port();
    let named = |port: u16| {
        name_holder(anyhow::anyhow!("listen tcp 127.0.0.1:{port}: bind: address already in use")).to_string()
    };
    assert!(named(port).contains("占用端口的是 app_native"), "{}", named(port));
    drop(own);
    assert!(named(port).ends_with("in use"));
    assert_eq!(name_holder(anyhow::anyhow!("other")).to_string(), "other");
}

/// A server for names, which is what gives this Mac for each. Gives its port.
fn answers_with_this_mac() -> u16 {
    let socket = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let port = socket.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let mut asked = [0; 512];
        while let Ok((size, from)) = socket.recv_from(&mut asked) {
            // The question ends with its name, which a zero closes, and four more bytes.
            let end = 12 + asked[12..size].iter().position(|b| *b == 0).unwrap() + 5;
            let is_a = asked[end - 3] == 1;
            let mut answer = asked[..end].to_vec();
            answer[2..12].copy_from_slice(&[0x81, 0x80, 0, 1, 0, u8::from(is_a), 0, 0, 0, 0]);
            if is_a {
                answer.extend([0xc0, 12, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4, 127, 0, 0, 1]);
            }
            let _ = socket.send_to(&answer, from);
        }
    });
    port
}

/// Needs the kernel and a network: `SING_BOX=/path/to/sing-box cargo test -- --ignored`.
#[test]
#[ignore]
fn leaves_a_dead_node() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::default();
    let nodes = "trojan://p@127.0.0.1:1#dead";
    store.add("A", "https://a.example").unwrap().nodes = core_lib::parse::parse(nodes).unwrap();
    store.save(&dir.path().join(STORE_FILE)).unwrap();
    let mut template = load_template(dir.path()).unwrap();
    leave_only_the_first(&mut template);
    template["inbounds"] = json!([]);
    template["outbounds"] = json!([
        { "type": "direct", "tag": "DIRECT" },
        { "type": "selector", "tag": "NODE", "nodes": {} },
        { "type": "selector", "tag": "PROXY", "outbounds": ["NODE", "AUTO"] },
        { "type": "urltest", "tag": "AUTO", "outbounds": ["DIRECT"], "nodes": {} },
    ]);
    std::fs::write(dir.path().join(TEMPLATE_FILE), template.to_string()).unwrap();

    start(dir.path()).unwrap();
    assert_eq!(failing_nodes(dir.path(), true).unwrap(), Some(vec!["A / dead".to_owned()]));
    assert_eq!(substitutes(dir.path(), "A / dead").unwrap(), [("PROXY".to_owned(), "AUTO".to_owned())]);
    leave(dir.path(), "A / dead").unwrap();
    let groups = api().unwrap().groups().unwrap();
    assert_eq!(node_behind(&groups, "PROXY"), "DIRECT");
    assert_eq!(failing_nodes(dir.path(), true).unwrap(), Some(vec![]));
    stop();
}

#[test]
fn knows_a_failure_until_the_node_answers() {
    let since = || lock(&DOWN).get("A / down").copied();
    note_answer("A / down");
    note_failure("A / down");
    let first = since();
    note_failure("A / down");
    assert!(first.is_some() && since() == first);
    note_answer("A / down");
    assert_eq!(since(), None);
}

/// Takes out the rules that come with the app and name sets and groups of its own.
fn leave_only_the_first(template: &mut Value) {
    template["route"]["rules"].as_array_mut().unwrap().retain(|r| r["group"].is_null() || r.get("ip_cidr").is_some());
}

/// What comes with the app names nothing that is not in it, and all it says is there in English.
#[test]
fn comes_with_rules_that_fit_together() {
    let mut shipped: Value = serde_json::from_str(include_str!("../template.json")).unwrap();
    let named = |value: &Value, key: &str| -> Vec<String> {
        value.as_array().unwrap().iter().map(|o| o[key].as_str().unwrap().to_owned()).collect()
    };
    let (ways, sets) = (named(&shipped["outbounds"], "tag"), named(&shipped["route"]["rule_set"], "tag"));
    let rules = shipped["route"]["rules"].as_array().unwrap();
    assert!(rules.iter().filter_map(|r| r["outbound"].as_str()).all(|way| ways.iter().any(|w| w == way)));
    let used: Vec<&str> =
        rules.iter().flat_map(|r| r["rule_set"].as_array()).flatten().filter_map(Value::as_str).collect();
    assert!(used.iter().all(|set| sets.iter().any(|s| s == set)) && sets.iter().all(|s| used.contains(&s.as_str())));
    // Each group is one run, or the page would show it in parts.
    let groups = core_lib::rule_groups::list(&shipped);
    let mut runs: Vec<&str> = rules.iter().filter_map(|r| r["group"].as_str()).collect();
    runs.dedup();
    assert_eq!(runs, groups.iter().map(|g| g.name.as_str()).collect::<Vec<_>>());
    assert!(groups.iter().all(|g| !g.detail.is_empty()));
    let off: Vec<_> = groups.iter().filter(|g| !g.on).map(|g| g.name.clone()).collect();
    assert_eq!(off, ["防止泄漏真实 IP"]);

    setup::in_english(&mut shipped, &serde_json::from_str(include_str!("../template.en.json")).unwrap());
    let said = |keys: &[&str]| keys.iter().map(|key| shipped[*key].to_string()).collect::<String>();
    let rules: String = core_lib::rules::list(&shipped).iter().map(|r| format!("{}{}", r.note, r.group)).collect();
    let all = said(&["rule_groups", "paused_groups"]) + &rules;
    assert!(!all.contains(|c: char| ('\u{3000}'..='\u{9fff}').contains(&c)), "{all}");
    assert_eq!(core_lib::rule_groups::list(&shipped).iter().filter(|g| !g.on).count(), 1);
}

/// The config a new user starts with. Runs the real sing-box too.
#[test]
#[ignore]
fn takes_what_comes_with_the_app() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    crate::rules::change(dir, |t| options::set_port(t, port)).unwrap();
    // Neither a node nor the rule sets are there yet.
    start(dir).unwrap();
    let now = |name: &str| {
        let groups = api().unwrap().groups().unwrap();
        groups.iter().find(|g| g.name == name).unwrap().now.clone()
    };
    assert_eq!(now("PROXY"), "DIRECT");
    assert!(!crate::rule_sets::update_due(dir, Some(60)).unwrap());
    let links = "trojan://p@127.0.0.1:1#dead";
    crate::subscriptions::change(dir, |store| store.add_manual("A", links)).unwrap();
    apply(dir).unwrap();
    assert_eq!((now("PROXY").as_str(), now("自动选择").as_str()), ("自动选择", "A / dead"));
    // Without its last node the computer is not cut off.
    let clear = |store: &mut Store| {
        store.subscriptions.clear();
        Ok(())
    };
    crate::subscriptions::change(dir, clear).unwrap();
    apply(dir).unwrap();
    assert_eq!(now("PROXY"), "DIRECT");
    // A network has its mode at once, and its way as soon as that has a node.
    let office = core_lib::networks::Network {
        router: "office".into(),
        name: "office".into(),
        mode: "global".into(),
        outbound: "自动选择".into(),
    };
    crate::rules::change(dir, |t| core_lib::networks::save(t, &office)).unwrap();
    let mode = || api().unwrap().mode().unwrap();
    crate::networks::enter(dir, "office");
    assert_eq!((mode().as_str(), now("PROXY").as_str()), ("global", "DIRECT"));
    crate::subscriptions::change(dir, |store| store.add_manual("A", links)).unwrap();
    apply(dir).unwrap();
    api().unwrap().select("PROXY", "A / dead").unwrap();
    crate::networks::enter(dir, "office");
    assert_eq!(now("PROXY"), "自动选择");
    crate::networks::enter(dir, "elsewhere");
    assert_eq!((mode().as_str(), now("PROXY").as_str()), ("rule", "A / dead"));
    // The mode goes back also when the node that was in use there is gone meanwhile.
    crate::networks::enter(dir, "office");
    let renamed = |store: &mut Store| {
        store.subscriptions.clear();
        store.add_manual("A", "trojan://p@127.0.0.1:1#other")
    };
    crate::subscriptions::change(dir, renamed).unwrap();
    apply(dir).unwrap();
    crate::networks::enter(dir, "elsewhere");
    assert_eq!(mode(), "rule");
    crate::rules::change(dir, |t| core_lib::networks::remove(t, "office")).unwrap();
    // A chosen node that goes is told of, and used again when it is back.
    api().unwrap().select("PROXY", "A / other").unwrap();
    take_lost();
    let put = |links: &'static str| {
        let put = move |store: &mut Store| {
            store.subscriptions.clear();
            store.add_manual("A", links)
        };
        crate::subscriptions::change(dir, put).unwrap();
        apply(dir).unwrap();
    };
    put(links);
    let lost = Lost { group: "PROXY".into(), node: "A / other".into(), now: "自动选择".into() };
    assert_eq!((take_lost(), take_lost()), (vec![lost], vec![]));
    put("trojan://p@127.0.0.1:1#other");
    assert_eq!((now("PROXY").as_str(), take_lost()), ("A / other", vec![]));
    // This needs a network: the node here is dead, and the site answers without it.
    let (node, direct, through) = compare(dir, "https://www.baidu.com/x").unwrap();
    assert_eq!((node.as_str(), direct.is_some(), through), ("A / other", true, None));
    api().unwrap().select("PROXY", "自动选择").unwrap();
    crate::subscriptions::change(dir, clear).unwrap();
    apply(dir).unwrap();
    // The rules of an import wait for their sets, which nothing reaches before its nodes are there.
    let (template, config) = (load_template(dir).unwrap(), dir.join("clash.yaml"));
    let text = "proxies:\n  - { name: n, type: trojan, server: 127.0.0.1, port: 1, password: p }\n\
                rule-providers:\n  ads: { type: http, behavior: domain, url: 'http://127.0.0.1:1/ads.txt' }\n\
                rules:\n  - RULE-SET,ads,REJECT\n";
    std::fs::write(&config, text).unwrap();
    crate::import::look(dir, config.to_str().unwrap()).unwrap();
    let report = crate::import::bring_in(dir, false).unwrap();
    assert_eq!((report.nodes, report.rules, report.sets.len()), (1, 1, 1));
    assert_eq!(rule_sets::list(&load_template(dir).unwrap(), dir).pop().unwrap().state.failures, 0);
    std::fs::write(dir.join(TEMPLATE_FILE), template.to_string()).unwrap();
    crate::subscriptions::change(dir, clear).unwrap();
    apply(dir).unwrap();
    // Who has only the first rules gets the others, though their sets are not there, and keeps a backup.
    let bare_bones = |t: &mut Value| {
        leave_only_the_first(t);
        t["outbounds"].as_array_mut().unwrap().truncate(3);
        t["route"]["rule_set"] = json!([]);
        core_lib::rules::add(t, "domain", "mine.example", "DIRECT", "", "Mine")
    };
    crate::rules::change(dir, bare_bones).unwrap();
    let kept = core_lib::backup::list(dir).len();
    let seen = crate::import::look_at_shipped(dir).unwrap();
    assert_eq!(core_lib::rules::list(&load_template(dir).unwrap()).len(), 3);
    let report = crate::import::bring_in(dir, false).unwrap();
    assert_eq!((report.rules, report.groups.len()), (seen.rules, 11));
    assert_eq!((now("YouTube").as_str(), core_lib::backup::list(dir).len()), ("PROXY", kept + 1));
    assert_eq!(core_lib::rules::list(&load_template(dir).unwrap())[0].value, "mine.example");
    std::fs::write(dir.join(TEMPLATE_FILE), template.to_string()).unwrap();
    apply(dir).unwrap();
    // Nor is it when the user chose the group by hand, and that is back with the nodes.
    crate::subscriptions::change(dir, |store| store.add_manual("A", links)).unwrap();
    apply(dir).unwrap();
    api().unwrap().select("PROXY", "A / dead").unwrap();
    api().unwrap().select("PROXY", "自动选择").unwrap();
    crate::subscriptions::change(dir, clear).unwrap();
    apply(dir).unwrap();
    assert_eq!(now("PROXY"), "DIRECT");
    api().unwrap().select("PROXY", "DIRECT").unwrap();
    crate::subscriptions::change(dir, |store| store.add_manual("A", links)).unwrap();
    apply(dir).unwrap();
    api().unwrap().select("PROXY", "A / dead").unwrap();
    crate::subscriptions::change(dir, clear).unwrap();
    apply(dir).unwrap();
    crate::subscriptions::change(dir, |store| store.add_manual("A", links)).unwrap();
    apply(dir).unwrap();
    assert_eq!(now("PROXY"), "A / dead");
    // One that ran as root leaves a file that only root may write.
    stop();
    let cache = dir.join(CACHE_FILE);
    std::fs::set_permissions(&cache, std::os::unix::fs::PermissionsExt::from_mode(0o444)).unwrap();
    start(dir).unwrap();
    assert_eq!(now("PROXY"), "A / dead");
    stop();
}

/// What the kernel does not go on with leaves all as it was. Needs the kernel only, as `takes_each_change`.
#[test]
#[ignore]
fn keeps_going_with_what_works() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let free = || TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    crate::rules::change(dir, |t| options::set_port(t, free())).unwrap();
    let add = |store: &mut Store| store.add_manual("A", "trojan://p@127.0.0.1:1#good");
    crate::subscriptions::change(dir, add).unwrap();
    crate::rules::change(dir, |t| rules::add_until(t, "domain", "old.example", "REJECT", "", now() - 9)).unwrap();
    start(dir).unwrap();
    let config = || std::fs::read_to_string(dir.join(CONFIG_FILE)).unwrap();
    let id = || kernel().as_ref().map(|r| r.id);
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(lookup(dir, "old.example").unwrap().0, "其他流量");
    let changed = Instant::now();
    crate::rules::change(dir, |t| rules::set_target(t, "final", "DIRECT")).unwrap();
    assert!(changed.elapsed() < SILENCE, "it is told from the log");
    crate::rules::change(dir, |t| rules::set_target(t, "final", "PROXY")).unwrap();

    // The kernel's check sees no port in use: it ends over that, and is there again with what it had.
    let (before, template, first) = (config(), load_template(dir).unwrap(), id());
    let other = TcpListener::bind("127.0.0.1:0").unwrap();
    let taken = other.local_addr().unwrap().port();
    let wrong = crate::rules::change(dir, |t| options::set_port(t, taken));
    assert!(wrong.unwrap_err().to_string().contains("address already in use"));
    assert!(id().is_some() && id() != first && poll(dir, false).unwrap().is_some());
    assert_eq!((config() == before, load_template(dir).unwrap() == template), (true, true));
    assert_eq!(lookup(dir, "a.example").unwrap().1.last().unwrap(), "A / good");
    // So does a rule that comes back without its set, and the kernel does not even hear of it.
    crate::rules::change(dir, |t| rule_sets::add_own(t, "mine", "+.d.example")).unwrap();
    crate::rules::change(dir, |t| rules::add(t, "rule_set", "mine", "DIRECT", "", "")).unwrap();
    let mine = rules::list(&load_template(dir).unwrap()).into_iter().find(|r| r.value == "mine").unwrap().key;
    let mut removed = String::new();
    crate::rules::change(dir, |t| rules::remove(t, &mine).map(|what| removed = what)).unwrap();
    crate::rules::change(dir, |t| rule_sets::remove(t, "mine")).unwrap();
    let now_id = id();
    assert!(crate::rules::change(dir, |t| rules::put_back(t, &removed)).is_err());
    assert!(id() == now_id && poll(dir, true).is_ok());

    // A download with nothing for this kernel in it is a failure, and what there was stays.
    let refused = |name: &str| {
        format!(
            r#"{{"type":"shadowsocks","tag":"{name}","server":"127.0.0.1","server_port":1,"method":"none-such","password":"p"}}"#
        )
    };
    let nodes = |all: &[String]| core_lib::parse::parse(&format!(r#"{{"outbounds":[{}]}}"#, all.join(","))).unwrap();
    let file = dir.join("check.json");
    let bad = nodes(&[refused("x")]);
    assert!(core_lib::kernel::refuses_all(&binary(dir), &bad, &file).unwrap().is_some());
    let good = r#"{"type":"trojan","tag":"g","server":"127.0.0.1","server_port":1,"password":"p"}"#.to_owned();
    let mixed = nodes(&[refused("x"), good]);
    assert_eq!(core_lib::kernel::refuses_all(&binary(dir), &mixed, &file).unwrap(), None);
    // Many of a kind cost no more than one.
    let many: Vec<String> = (0..60).map(|i| refused(&format!("x{i}"))).collect();
    crate::subscriptions::change(dir, |store| {
        store.subscriptions[0].nodes = nodes(&many);
        Ok(())
    })
    .unwrap();
    let start = Instant::now();
    apply(dir).unwrap();
    assert!(start.elapsed() < Duration::from_secs(2), "{:?}", start.elapsed());
    assert_eq!(skipped().len(), 60);

    // A port with a limit that another program has opens once that is gone.
    let port = |port: u16| ports::Port {
        port,
        outbound: "DIRECT".into(),
        rules: vec![],
        note: String::new(),
        login: None,
        limit: ports::Limit { down: 1.0, up: 0.0 },
        to: None,
        inner: None,
    };
    crate::rules::change(dir, |t| ports::save(t, None, &port(taken))).unwrap();
    assert_eq!(relays::taken(), [taken]);
    drop(other);
    relays::open(&active().ports);
    assert!(relays::taken().is_empty() && std::net::TcpStream::connect(("127.0.0.1", taken)).is_ok());
    // The user's word counts while it is changed.
    halt();
    assert!(!is_wanted() && poll(dir, true).is_err());
}

/// Needs the real kernel. Shares its state with the others, so it runs by itself.
#[test]
#[ignore]
fn opens_sites_by_names_of_the_user() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let mut store = Store::default();
    store.add_manual("Secret", "trojan://p@127.0.0.1:1#Hidden").unwrap();
    store.save(&dir.join(STORE_FILE)).unwrap();
    let mut template = load_template(dir).unwrap();
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    options::set_port(&mut template, port).unwrap();
    template["route"]["final"] = json!("DIRECT");
    core_lib::names::write(&mut template, "a.example 127.0.0.1\n+.corp.example dns 127.0.0.1:9").unwrap();
    std::fs::write(dir.join(TEMPLATE_FILE), template.to_string()).unwrap();
    start(dir).unwrap();

    // The address is this Mac, where nothing listens, or something that is no `a.example`.
    let found = visit(dir, "https://a.example/x").unwrap();
    assert_eq!(found.way, ["DIRECT"]);
    let (problem, reason) = found.answer.unwrap_err();
    assert!(problem == Problem::Tls || reason.contains("127.0.0.1:443"), "{problem:?} {reason}");
    let (problem, reason) = visit(dir, "git.corp.example").unwrap().answer.unwrap_err();
    assert!([Problem::Dns, Problem::Timeout].contains(&problem), "{problem:?} {reason}");

    let report = crate::report::write(dir).unwrap();
    assert!(report.contains("<host>") && !report.contains("127.0.0.1"), "{report}");
    assert!(!report.contains("Secret") && !report.contains("Hidden") && !report.contains("example"), "{report}");
    println!("{report}");
    halt();
}

/// A proxy that notes who it is asked for, and says yes to all.
fn proxy() -> (u16, std::sync::mpsc::Receiver<String>) {
    use std::io::{BufRead, BufReader, Write};
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (seen, all) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let (stream, seen) = (stream.unwrap(), seen.clone());
            std::thread::spawn(move || {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                while reader.read_line(&mut line).is_ok_and(|n| n > 0) {
                    if line.starts_with("CONNECT") {
                        let _ = seen.send(line.split(' ').nth(1).unwrap_or_default().to_owned());
                    }
                    if line == "\r\n" {
                        let _ = (&stream).write_all(b"HTTP/1.1 200 OK\r\n\r\n");
                    }
                    line.clear();
                }
            });
        }
    });
    (port, all)
}

/// Needs the kernel only, as `takes_each_change`.
#[test]
#[ignore]
fn keeps_to_the_way_in_and_out() {
    use std::io::Write;
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let ((entry, at_entry), (landing, _at_landing)) = (proxy(), proxy());
    let node =
        |name: &str, port: u16| json!({ "type": "http", "tag": name, "server": "127.0.0.1", "server_port": port });
    let mut store = Store::default();
    store.add_manual("A", &json!({ "outbounds": [node("in", entry), node("out", landing)] }).to_string()).unwrap();
    store.add_chain("", "A / in", "A / out").unwrap();
    store.save(&dir.join(STORE_FILE)).unwrap();
    let mut template = load_template(dir).unwrap();
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    options::set_port(&mut template, port).unwrap();
    template["route"]["final"] = json!("DIRECT");
    let group = |name: &str, filter: &str, locked: bool| groups::Group {
        name: name.into(),
        choice: Choice::User,
        members: vec!["DIRECT".into()],
        nodes: Some(groups::Nodes { filter: filter.into(), ..Default::default() }),
        locked,
    };
    groups::save(&mut template, None, &group("LOCKED", "^in$", true)).unwrap();
    groups::save(&mut template, None, &group("CHAIN", "→", true)).unwrap();
    rules::add(&mut template, "domain", "chain.example", "CHAIN", "", "").unwrap();
    rules::add(&mut template, "domain_suffix", "locked.example", "LOCKED", "", "").unwrap();
    rules::add(&mut template, "domain", "not.locked.example", "REJECT", "", "").unwrap();
    std::fs::write(dir.join(TEMPLATE_FILE), template.to_string()).unwrap();
    start(dir).unwrap();

    let ask = |host: &str| {
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(stream, "CONNECT {host}:443 HTTP/1.1\r\nHost: {host}:443\r\n\r\n").unwrap();
        stream
    };
    let next = |wanted: &str| {
        let is_it = |_: &()| at_entry.recv_timeout(Duration::from_secs(5)).unwrap().starts_with(wanted);
        assert!(std::iter::repeat_n((), 20).any(|()| is_it(&())), "{wanted}");
    };
    for mode in ["rule", "direct", "global"] {
        set_mode(mode).unwrap();
        let _stream = ask("a.locked.example");
        next("a.locked.example:443");
        // The order of the rules holds.
        assert_eq!(lookup(dir, "not.locked.example").unwrap().0, "完整域名 not.locked.example");
    }
    set_mode("direct").unwrap();
    assert_eq!(lookup(dir, "other.example").unwrap().0, "直连模式");
    let members = api().unwrap().groups().unwrap().into_iter().find(|g| g.name == "LOCKED").unwrap().members;
    assert_eq!(members, ["A / in"]);
    assert!(crate::rules::change(dir, |t| rules::set_target(t, "final", "LOCKED")).is_err());
    // In by the one, and asked there for the other.
    let mut stream = ask("chain.example");
    let _ = stream.write_all(b"x");
    next(&format!("127.0.0.1:{landing}"));
    // The kernel says yes to an id it does not know, too.
    let until = |is_there: bool| {
        (0..30).find_map(|_| {
            std::thread::sleep(Duration::from_millis(100));
            let all = Monitor::new(api().unwrap()).poll().unwrap().connections;
            let id = all.into_iter().find(|c| c.host.starts_with("a.locked.example")).map(|c| c.id);
            (id.is_some() == is_there).then_some(id.unwrap_or_default())
        })
    };
    let _stream = ask("a.locked.example");
    let id = until(true).unwrap();
    api().unwrap().close(Some(&id)).unwrap();
    assert!(until(false).is_some());

    // This Mac by its own address is a device like others. One that goes directly still meets both.
    let address = lan::addresses().first().copied().expect("this needs a local network");
    crate::lan::set(dir, Share::Proxy).unwrap();
    crate::rules::change(dir, |t| {
        rules::add(t, "domain_suffix", "ads.example", "REJECT", "", "")?;
        let outbound = "DIRECT".into();
        core_lib::devices::save(
            t,
            &core_lib::devices::Device {
                key: address.to_string(),
                name: String::new(),
                outbound,
                ..Default::default()
            },
        )
    })
    .unwrap();
    let as_device = |host: &str| {
        let mut stream = std::net::TcpStream::connect((address, port)).unwrap();
        write!(stream, "CONNECT {host}:443 HTTP/1.1\r\nHost: {host}:443\r\n\r\n").unwrap();
        stream
    };
    // The log is followed again a moment after a new config.
    std::thread::sleep(Duration::from_secs(2));
    for mode in ["rule", "direct"] {
        set_mode(mode).unwrap();
        let _stream = as_device("b.locked.example");
        next("b.locked.example:443");
        clear_closed();
        let _stream = as_device("x.ads.example");
        std::thread::sleep(Duration::from_secs(1));
        let blocked = closed().into_iter().map(|(c, _)| c).find(|c| c.host == "x.ads.example:443").unwrap();
        assert_eq!((blocked.rule.as_str(), blocked.chain), ("域名 ads.example", vec!["REJECT".to_owned()]));
        assert!(blocked.source.starts_with(&address.to_string()) && !blocked.start.is_empty());
    }
    halt();
}

/// Everything the pages change, with the kernel that has to take it. Needs the kernel only:
/// `SING_BOX=/path/to/sing-box cargo test -- --ignored`.
#[test]
#[ignore]
fn takes_each_change() {
    use core_lib::groups::{Choice, Group, Nodes};
    use std::io::{Read, Write};
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let set = |domain: &str| {
        let (from, to) = (dir.join("set.json"), dir.join("set.srs"));
        let text = json!({ "version": 3, "rules": [{ "domain_suffix": [domain] }] }).to_string();
        std::fs::write(&from, text).unwrap();
        let mut compile = std::process::Command::new(binary(dir));
        compile.args(["rule-set", "compile", "-o"]).arg(&to).arg(from);
        assert!(compile.status().unwrap().success());
        to
    };
    let file = set("one.example");
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/set.srs", server.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in server.incoming() {
            let mut stream = stream.unwrap();
            let _ = stream.read(&mut [0; 4096]);
            let body = std::fs::read(&file).unwrap();
            let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            stream.write_all(&[head.as_bytes(), &body].concat()).unwrap();
        }
    });
    let free = || TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut store = Store::default();
    store.add_manual("Own", "trojan://p@127.0.0.1:1#HK\ntrojan://p@127.0.0.1:1#JP").unwrap();
    store.save(&dir.join(STORE_FILE)).unwrap();
    let mut template = load_template(dir).unwrap();
    options::set_port(&mut template, free()).unwrap();
    template["route"]["final"] = json!("DIRECT");
    // Downloads take the first group then, and the node here is dead.
    let direct = json!({ "type": "selector", "tag": "OUT", "outbounds": ["DIRECT"] });
    template["outbounds"].as_array_mut().unwrap().insert(0, direct);
    leave_only_the_first(&mut template);
    template["route"]["rule_set"] = json!([{ "type": "remote", "tag": "set", "format": "binary", "url": url.clone() }]);
    std::fs::write(dir.join(TEMPLATE_FILE), template.to_string()).unwrap();
    start(dir).unwrap();

    // Rules of each kind.
    let kinds = [
        ("rule_set", "set"),
        ("port", "1-9"),
        ("port", "81"),
        ("domain_keyword", "ads"),
        ("domain", "b.example"),
        ("process_name", "A (b)-c.app"),
    ];
    for (kind, value) in kinds {
        crate::rules::change(dir, |t| rules::add(t, kind, value, "REJECT", "", "")).unwrap();
    }
    assert!(crate::rules::change(dir, |t| rules::add(t, "rule_set", "none", "REJECT", "", "")).is_err());
    // The kernel sees changed rules a moment later.
    let moment = Duration::from_millis(1500);
    std::thread::sleep(moment);
    let way = |address: &str| lookup(dir, address).unwrap().0;
    assert_eq!((way("a.one.example"), way("two.example")), ("规则集 set".into(), "其他流量".into()));

    // A connection outlives changes of plain rules, which are in use all the same.
    let echo = TcpListener::bind("127.0.0.1:0").unwrap();
    let through = |port: u16| {
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", super::port(dir).unwrap())).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        write!(stream, "CONNECT 127.0.0.1:{port} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").unwrap();
        let read = stream.read(&mut [0; 1024]);
        read.is_ok_and(|n| n > 0).then_some(stream)
    };
    let echo_port = echo.local_addr().unwrap().port();
    let mut program = through(echo_port).unwrap();
    let (mut server, _) = echo.accept().unwrap();
    let config = || std::fs::read_to_string(dir.join(CONFIG_FILE)).unwrap();
    let before = config();
    let refuse = |t: &mut Value| rules::add(t, "port", &echo_port.to_string(), "REJECT", "", "");
    crate::rules::change(dir, refuse).unwrap();
    crate::rules::change(dir, |t| rules::add(t, "domain", "c.example", "PROXY", "", "")).unwrap();
    std::thread::sleep(moment);
    assert_eq!((way("c.example"), config() == before), ("完整域名 c.example".into(), true));
    // The kernel answers before it looks at the rules, so only the server tells.
    let _refused = through(echo_port);
    std::thread::sleep(Duration::from_millis(300));
    echo.set_nonblocking(true).unwrap();
    assert!(echo.accept().is_err());
    program.write_all(b"still").unwrap();
    let mut heard = [0; 5];
    server.read_exact(&mut heard).unwrap();
    assert_eq!(&heard, b"still");
    // What the kernel could not read is refused, and changes nothing.
    let wrong = crate::rules::change(dir, |t| rules::add(t, "ip_cidr", "1.2.3", "REJECT", "", ""));
    assert!(wrong.unwrap_err().to_string().contains("配置无效"));
    assert_eq!((way("c.example"), config() == before), ("完整域名 c.example".into(), true));
    // Each was counted, the refused one too.
    let hits = |label: &str| {
        let rule = rules::list(&load_template(dir).unwrap()).into_iter().find(|r| r.label == label).unwrap();
        records::with(dir, |r| r.hits.of(&rule.condition).count)
    };
    assert_eq!((hits("完整域名"), hits("端口")), (2, 1));

    // Those of a paused group do not count, and its connections stay.
    crate::rules::change(dir, |t| rules::add(t, "domain", "c.example", "REJECT", "", "Own")).unwrap();
    for (on, met) in [(false, "其他流量"), (true, "完整域名 c.example")] {
        crate::rules::change(dir, |t| rule_groups::set_on(t, "Own", on)).unwrap();
        std::thread::sleep(moment);
        assert_eq!((way("c.example").as_str(), config() == before), (met, true));
    }

    // One that ends goes by itself, and the rule for good decides again. No connection minds either.
    let passing = |t: &mut Value| rules::add_until(t, "domain", "c.example", "DIRECT", "", now() + 2);
    crate::rules::change(dir, passing).unwrap();
    let ways = || rules::list(&load_template(dir).unwrap()).into_iter().filter(|r| r.value == "c.example").count();
    assert_eq!((ways(), config() == before), (2, true));
    std::thread::sleep(Duration::from_secs(3));
    poll(dir, false).unwrap();
    std::thread::sleep(moment);
    assert_eq!((ways(), config() == before), (1, true));

    // So does one the user writes, when they change what is in it.
    crate::rules::change(dir, |t| rule_sets::add_own(t, "mine", "# work\n+.d.example")).unwrap();
    crate::rules::change(dir, |t| rules::add(t, "rule_set", "mine", "DIRECT", "", "")).unwrap();
    assert_eq!((way("a.d.example"), way("e.example")), ("规则集 mine".into(), "其他流量".into()));
    let before = config();
    crate::rules::change(dir, |t| rule_sets::edit(t, "mine", "e.example\nDOMAIN-REGEX,^f[0-9]{1,3}$")).unwrap();
    std::thread::sleep(moment);
    for (address, met) in [("a.d.example", "其他流量"), ("e.example", "规则集 mine"), ("f12", "规则集 mine")]
    {
        assert_eq!(way(address), met, "{address}");
    }
    // A wrong pattern would keep the kernel from its next start.
    let wrong = crate::rules::change(dir, |t| rule_sets::edit(t, "mine", "DOMAIN-REGEX,a(b"));
    assert!(wrong.unwrap_err().to_string().contains("配置无效"));
    assert_eq!((way("e.example"), config() == before), ("规则集 mine".into(), true));

    // A service brings the sets it needs, and uses one that is there already.
    let names = || rule_sets::list(&load_template(dir).unwrap(), dir).into_iter().map(|s| s.name);
    let sets = [("again".to_owned(), url.clone()), ("more".to_owned(), format!("{url}?more"))];
    let add = |t: &mut Value, name: &str| rules::add(t, "rule_set", name, "REJECT", "", "Service");
    crate::rule_sets::add_with_rules(dir, &sets, add).unwrap();
    assert!(names().any(|n| n == "more") && !names().any(|n| n == "again"));
    let first: Vec<String> = rules::list(&load_template(dir).unwrap()).into_iter().map(|r| r.value).take(2).collect();
    assert_eq!(first, ["set", "more"]);
    crate::rules::change(dir, |t| rule_groups::remove(t, "Service")).unwrap();
    // One can come from elsewhere, but not from where there is nothing to use.
    crate::rule_sets::set_url(dir, "more", &format!("{url}?other")).unwrap();
    assert!(crate::rule_sets::set_url(dir, "more", "http://127.0.0.1:1/none.srs").is_err());
    let more = rule_sets::list(&load_template(dir).unwrap(), dir).into_iter().find(|s| s.name == "more").unwrap();
    assert!(more.url.unwrap().ends_with("?other"));
    crate::rules::change(dir, |t| rule_sets::remove(t, "more")).unwrap();
    crate::rules::change(dir, |t| rules::add(t, "rule_set", "set", "REJECT", "", "")).unwrap();

    // The sets come from files, and a new one is used without a reload.
    assert!(crate::rule_sets::update(dir, |_| true).unwrap());
    assert!(config().contains("rule-sets"));
    let before = config();
    set("two.example");
    crate::rule_sets::update(dir, |_| true).unwrap();
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!((way("a.one.example"), way("two.example")), ("其他流量".into(), "规则集 set".into()));
    assert_eq!(config(), before);

    // Groups of both kinds, one with a new name that is in use.
    let nodes =
        Some(Nodes { filter: "(?i)hk".into(), subscriptions: vec!["Own".into()], countries: vec![], services: vec![] });
    let hk = Group { name: "香港".into(), choice: Choice::Delay, members: vec![], nodes, locked: false };
    crate::groups::save(dir, None, &hk).unwrap();
    let user = Group {
        name: "TV".into(),
        choice: Choice::User,
        members: vec!["香港".into(), "DIRECT".into()],
        nodes: None,
        locked: false,
    };
    crate::groups::save(dir, None, &user).unwrap();
    api().unwrap().select("TV", "DIRECT").unwrap();
    crate::groups::save(dir, Some("TV"), &Group { name: "电视".into(), ..user }).unwrap();
    crate::groups::save(dir, Some("香港"), &Group { name: "HK".into(), ..hk }).unwrap();
    let groups = api().unwrap().groups().unwrap();
    let find = |name: &str| groups.iter().find(|g| g.name == name).unwrap();
    assert_eq!(find("HK").members, ["Own / HK"]);
    assert_eq!((find("电视").now.as_str(), find("电视").members[0].as_str()), ("DIRECT", "HK"));
    // One that takes the nodes in keeps what was chosen, and any of them can be.
    assert!(!takes_nodes("电视"));
    crate::groups::add_nodes(dir, &["电视".into()]).unwrap();
    assert!(takes_nodes("电视"));
    let tv = || api().unwrap().groups().unwrap().into_iter().find(|g| g.name == "电视").unwrap();
    assert_eq!((tv().now.as_str(), &tv().members[2..]), ("DIRECT", &["Own / HK".into(), "Own / JP".into()][..]));
    api().unwrap().select("电视", "Own / JP").unwrap();
    assert_eq!(tv().now, "Own / JP");
    // The kernel remembers that node, but it does not come back by itself with the others.
    let members = vec!["HK".into(), "DIRECT".into()];
    let without = Group { name: "电视".into(), choice: Choice::User, members, nodes: None, locked: false };
    crate::groups::save(dir, Some("电视"), &without).unwrap();
    assert_eq!(tv().now, "HK");
    crate::groups::add_nodes(dir, &["电视".into()]).unwrap();
    assert_eq!((tv().now.as_str(), tv().members.len()), ("HK", 4));
    // Nor when they come in by the group's editor.
    api().unwrap().select("电视", "Own / JP").unwrap();
    crate::groups::save(dir, Some("电视"), &without).unwrap();
    crate::groups::save(dir, Some("电视"), &Group { nodes: Some(Nodes::default()), ..without }).unwrap();
    assert_eq!((tv().now.as_str(), tv().members.len()), ("HK", 4));
    assert!(crate::rules::change(dir, |t| core_lib::groups::remove(t, "HK")).is_err());
    for name in ["电视", "HK"] {
        crate::rules::change(dir, |t| core_lib::groups::remove(t, name)).unwrap();
    }

    // One that goes by speed is the app's to choose, and leaves a node that does not answer.
    let fast = Group {
        name: "Fast".into(),
        choice: Choice::Speed,
        members: vec!["DIRECT".into()],
        nodes: Some(Nodes::default()),
        locked: false,
    };
    crate::groups::save(dir, None, &fast).unwrap();
    let is_selectable = super::groups().unwrap().iter().find(|g| g.name == "Fast").unwrap().selectable;
    assert!(is_by_speed("Fast") && !is_selectable);
    crate::rules::change(dir, |t| core_lib::groups::remove(t, "Fast")).unwrap();
    assert!(!is_by_speed("Fast"));

    // Other devices reach the proxy at this Mac's own address, and the kernel takes the gateway's config.
    assert!(!lan::addresses().is_empty(), "this needs a local network");
    if let Some(address) = lan::addresses().first() {
        assert!(std::net::TcpStream::connect((*address, super::port(dir).unwrap())).is_err());
        crate::lan::set(dir, Share::Proxy).unwrap();
        let port = super::port(dir).unwrap();
        // This Mac by its own address is a device like others: it goes the way of its hardware address.
        let server = TcpListener::bind("0.0.0.0:0").unwrap();
        server.set_nonblocking(true).unwrap();
        let to = server.local_addr().unwrap().port();
        let reaches = |login: &str| {
            let mut stream = std::net::TcpStream::connect((*address, port)).unwrap();
            // One public address of this Mac's own is not to be had, so a name stands in for it.
            write!(stream, "CONNECT {address}:{to} HTTP/1.1\r\nHost: x\r\n{login}\r\n").unwrap();
            std::thread::sleep(Duration::from_millis(500));
            server.accept().is_ok()
        };
        assert!(reaches(""));
        // What only listens to this Mac stays its own, by whatever name a device asks for it. Here the server
        // for names says that `me.example` is this Mac.
        let private = TcpListener::bind("127.0.0.1:0").unwrap();
        private.set_nonblocking(true).unwrap();
        let hidden = private.local_addr().unwrap().port();
        let names = answers_with_this_mac();
        crate::rules::change(dir, |t| {
            let own = json!({ "type": "udp", "tag": "own", "server": "127.0.0.1", "server_port": names });
            t["dns"]["servers"].as_array_mut().unwrap().push(own);
            t["route"]["default_domain_resolver"] = json!("own");
            rules::add(t, "domain", "me.example", "DIRECT", "", "")
        })
        .unwrap();
        std::thread::sleep(moment);
        let asks = |from: std::net::IpAddr, host: &str| {
            let mut stream = std::net::TcpStream::connect((from, port)).unwrap();
            write!(stream, "CONNECT {host}:{hidden} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
            std::thread::sleep(Duration::from_millis(700));
            private.accept().is_ok()
        };
        let own = std::net::IpAddr::from([127, 0, 0, 1]);
        for host in ["127.0.0.1", "[::ffff:127.0.0.1]", "localhost", "me.example"] {
            assert!(!asks((*address).into(), host) && asks(own, host), "{host}");
        }
        let login = core_lib::lan::Login { user: "tv".into(), password: "secret".into() };
        crate::settings::change(dir, |s| s.login = Some(login)).unwrap();
        apply(dir).unwrap();
        assert!(!reaches("") && reaches("Proxy-Authorization: Basic dHY6c2VjcmV0\r\n"));
        crate::settings::change(dir, |s| s.login = None).unwrap();
        let held = |outbound: &str| {
            let device = core_lib::devices::Device {
                key: address.to_string(),
                name: String::new(),
                outbound: outbound.into(),
                ..Default::default()
            };
            crate::rules::change(dir, |t| core_lib::devices::save(t, &device)).unwrap();
            let mut stream = std::net::TcpStream::connect((*address, port)).unwrap();
            write!(stream, "CONNECT 203.0.113.7:80 HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
            std::thread::sleep(Duration::from_millis(400));
            let open = Monitor::new(api().unwrap()).poll().unwrap().connections;
            let from =
                |c: &&Connection| c.host.starts_with("203.0.113.7") && c.source.starts_with(&address.to_string());
            (open.iter().find(from).map(explain), crate::devices::list(dir).unwrap())
        };
        assert_eq!(held("REJECT").0, None);
        let (rule, devices) = held("DIRECT");
        assert_eq!(rule.as_deref(), Some("设备的线路"));
        assert_eq!((devices.len(), devices[0].device.outbound.as_str()), (1, "DIRECT"));
        held("");
        assert!(crate::lan::set(dir, Share::Gateway).unwrap_err().to_string().contains("TUN"));
        crate::lan::set(dir, Share::Off).unwrap();
        let mut template = load_template(dir).unwrap();
        lan::share(&mut template, Share::Gateway, &[*address], None);
        let built = config::build(&template, &[], &[]).unwrap();
        assert!(built.config.to_string().contains("lan-dns-"));
        let file = dir.join("gateway.json");
        std::fs::write(&file, built.config.to_string()).unwrap();
        assert_eq!(core_lib::kernel::check(&binary(dir), &file).unwrap(), None);
    }

    // A config of another program, with a set the kernel cannot read and one that is not there.
    let list = dir.join("list.txt");
    std::fs::write(&list, "+.three.example\n").unwrap();
    let served = TcpListener::bind("127.0.0.1:0").unwrap();
    let host = served.local_addr().unwrap();
    std::thread::spawn(move || {
        for stream in served.incoming() {
            let mut stream = stream.unwrap();
            let read = stream.read(&mut [0; 4096]);
            let _ = read;
            let body = std::fs::read(&list).unwrap();
            let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            stream.write_all(&[head.as_bytes(), &body].concat()).unwrap();
        }
    });
    let other = dir.join("other.yaml");
    let text = format!(
        "proxies:\n  - {{ name: N, type: trojan, server: 127.0.0.1, port: 1, password: p }}\n\
         proxy-groups:\n  - {{ name: Mine, type: select, proxies: [N, DIRECT] }}\n\
         rule-providers:\n  three: {{ type: http, url: 'http://{host}/three.txt' }}\n  \
         gone: {{ type: http, url: 'http://127.0.0.1:1/x.txt' }}\n\
         rules:\n  - RULE-SET,three,Mine\n  - RULE-SET,gone,Mine\n  - DOMAIN,d.example,Mine\n"
    );
    std::fs::write(&other, text).unwrap();
    let before = load_template(dir).unwrap();
    let report = crate::import::look(dir, other.to_str().unwrap()).unwrap();
    assert_eq!((report.rules, report.sets.len(), load_template(dir).unwrap() == before), (3, 2, true));
    let report = crate::import::bring_in(dir, false).unwrap();
    assert_eq!((report.name.as_str(), report.rules, report.sets.clone()), ("other", 2, vec!["three".to_owned()]));
    assert_eq!((way("a.three.example"), way("d.example")), ("规则集 three".into(), "完整域名 d.example".into()));
    // The first is the one in use there.
    let mine = super::groups().unwrap().into_iter().find(|g| g.name == "Mine").unwrap();
    assert_eq!((mine.members, mine.now.as_str()), (vec!["other / N".to_owned(), "DIRECT".into()], "other / N"));
    crate::rules::change(dir, |t| core_lib::rule_groups::remove(t, "other")).unwrap();
    assert_eq!(way("b.example"), "完整域名 b.example");

    // Another port, but none that is taken.
    let (new, taken) = (free(), TcpListener::bind("127.0.0.1:0").unwrap());
    assert!(check_port(dir, taken.local_addr().unwrap().port()).is_err());
    check_port(dir, new).unwrap();
    crate::rules::change(dir, |t| options::set_port(t, new)).unwrap();
    assert_eq!(port(dir).unwrap(), new);
    assert!(std::net::TcpStream::connect(("127.0.0.1", new)).is_ok());
    assert_eq!(way("b.example"), "完整域名 b.example");

    // A port of its own way goes it whatever the mode says, and closes again.
    let own = |outbound: &str| ports::Port {
        port: free(),
        outbound: outbound.into(),
        rules: vec![],
        note: String::new(),
        login: None,
        limit: Default::default(),
        to: None,
        inner: None,
    };
    let (direct, dead, gone) = (own("DIRECT"), own("Own / HK"), own("Own / gone"));
    for port in [&direct, &dead, &gone] {
        crate::rules::change(dir, |t| ports::save(t, None, port)).unwrap();
    }
    assert!(check_port(dir, direct.port).is_ok());
    set_mode("global").unwrap();
    let target = TcpListener::bind("127.0.0.1:0").unwrap();
    target.set_nonblocking(true).unwrap();
    let to = target.local_addr().unwrap().port();
    for (port, arrives) in [(&gone, false), (&dead, false), (&direct, true)] {
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", port.port)).unwrap();
        write!(stream, "CONNECT 127.0.0.1:{to} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").unwrap();
        std::thread::sleep(Duration::from_millis(500));
        assert_eq!(target.accept().is_ok(), arrives, "{}", port.outbound);
    }
    // Its own rules come before the way for the rest, which is a node that is not there.
    let own = vec![rules::make(&json!({}), "port", &to.to_string(), "DIRECT").unwrap()];
    crate::rules::change(dir, |t| ports::save(t, Some(dead.port), &ports::Port { rules: own, ..dead.clone() }))
        .unwrap();
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", dead.port)).unwrap();
    write!(stream, "CONNECT 127.0.0.1:{to} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").unwrap();
    std::thread::sleep(Duration::from_millis(500));
    assert!(target.accept().is_ok());
    let open = Monitor::new(api().unwrap()).poll().unwrap().connections;
    let rule = open.iter().map(explain).find(|r| r.contains(&dead.port.to_string()));
    assert_eq!(rule, Some(format!("代理端口 {}：端口 {to}", dead.port)));
    // One with a password lets nobody else in.
    let login = Some(core_lib::lan::Login { user: "tv".into(), password: "secret".into() });
    let closed = ports::Port { login, ..direct.clone() };
    crate::rules::change(dir, |t| ports::save(t, Some(direct.port), &closed)).unwrap();
    for (login, arrives) in [("", false), ("Proxy-Authorization: Basic dHY6c2VjcmV0\r\n", true)] {
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", direct.port)).unwrap();
        write!(stream, "CONNECT 127.0.0.1:{to} HTTP/1.1\r\nHost: x\r\n{login}\r\n").unwrap();
        std::thread::sleep(Duration::from_millis(500));
        assert_eq!(target.accept().is_ok(), arrives, "{login}");
    }
    // One with a limit is the app's, which passes on so much a second to where the kernel listens.
    let source = TcpListener::bind("127.0.0.1:0").unwrap();
    let from = source.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in source.incoming() {
            let _ = stream.unwrap().write_all(&vec![7; 500_000]);
        }
    });
    let download = |port: u16| {
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(stream, "CONNECT 127.0.0.1:{from} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        let start = Instant::now();
        let mut all = vec![];
        stream.read_to_end(&mut all).unwrap();
        assert!(all.len() >= 500_000);
        start.elapsed().as_secs_f64()
    };
    let limit = |down: f64| {
        let port = ports::Port { limit: ports::Limit { down, up: 0.0 }, ..direct.clone() };
        crate::rules::change(dir, |t| ports::save(t, Some(direct.port), &port)).unwrap();
    };
    limit(4.0);
    let slow = download(direct.port);
    assert!((0.7..1.8).contains(&slow), "{slow}");
    let before = config();
    limit(40.0);
    assert!(download(direct.port) < 0.5 && config() == before);
    limit(0.0);
    assert!(download(direct.port) < 0.5 && config() != before);
    set_mode("rule").unwrap();
    crate::rules::change(dir, |t| ports::remove(t, direct.port)).unwrap();
    assert!(std::net::TcpStream::connect(("127.0.0.1", direct.port)).is_err());
    assert_eq!(way("b.example"), "完整域名 b.example");

    // A set that is there is added, and one that is not is not.
    assert!(crate::rule_sets::add(dir, "gone", "http://127.0.0.1:1/x.srs").is_err());
    crate::rule_sets::add(dir, "more", &url).unwrap();
    crate::rules::change(dir, |t| rules::add(t, "rule_set", "more", "PROXY", "", "")).unwrap();
    assert_eq!(way("two.example"), "规则集 more");
    // Both sets have the same in them now, so the later one never matches.
    let covered = core_lib::covered::list(&load_template(dir).unwrap(), dir, &binary(dir));
    assert!(covered.iter().any(|c| c.key.contains(r#"["set"]"#) && c.by == ["规则集 more"]), "{covered:?}");
    stop();
}

/// The kernel takes the config with a Tailscale network, and goes on when nobody answers for that. Needs the kernel
/// only, as `takes_each_change`.
#[test]
#[ignore]
fn joins_a_tailnet() {
    use crate::tailscale::{
        State, allow, asked, ignore_port, log_out, note, set_direct_port, set_guests, set_networks, set_on, set_ports,
        set_server, state,
    };
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    crate::rules::change(dir, |t| options::set_port(t, port)).unwrap();
    // Nothing of this test is to reach Tailscale itself.
    let server = "http://127.0.0.1:9".to_owned();
    settings::change(dir, |s| s.tailscale_server = server).unwrap();
    start(dir).unwrap();
    assert_eq!(state(dir).unwrap(), State::Off);
    assert!(log_out(dir).is_err());
    set_on(dir, true).unwrap();
    let State::Known(known) = state(dir).unwrap() else { panic!("the kernel says nothing") };
    assert!(!known.state.is_empty() && known.state != "Running", "{known:?}");
    // Its port stays, so a change of the rules alone still leaves the kernel as it is.
    let config = || std::fs::read(dir.join(CONFIG_FILE)).unwrap();
    let before = config();
    crate::rules::change(dir, |t| rules::add(t, "domain", "more.example", "DIRECT", "", "")).unwrap();
    assert_eq!(config(), before);
    // Nor does it load its config again over a port that opens or closes.
    let ports = || {
        let files = std::fs::read_dir(dir.join(slots::FOLDER)).unwrap().flatten();
        let all: Vec<String> = files.filter_map(|f| std::fs::read_to_string(f.path()).ok()).collect();
        [5900, 5901, 5902].map(|port| all.iter().any(|text| text.contains(&port.to_string())))
    };
    let ask_from = |from: &str, port: u16| {
        let source = format!("{from}:5000");
        note(&Destination { source, is_udp: true, ..Destination::new("127.0.0.1", port) });
    };
    let ask = |port: u16| ask_from("100.64.0.9", port);
    let waiting = || asked(dir).unwrap().iter().map(|a| a.port).collect::<Vec<_>>();
    // One that goes through this Mac to a name with such an address is none.
    let addresses = ["198.19.0.4", "127.0.0.1"].map(|a| a.parse().unwrap()).to_vec();
    note(&Destination { source: "100.64.0.9:1".into(), addresses, port: 5903, ..Destination::default() });
    [5900, 5901, 5902, 5901, port].into_iter().for_each(ask);
    // Each once, the last first, and not the app's own.
    assert_eq!(waiting(), [5901, 5902, 5900]);
    allow(dir, 5901, "100.64.0.9").unwrap();
    allow(dir, 5900, "100.64.0.9").unwrap();
    ignore_port(dir, 5902).unwrap();
    ask(5902);
    assert_eq!((waiting(), ports()), (vec![], [true, true, false]));
    assert!(allow(dir, port, "100.64.0.9").is_err());
    // Nor what nobody asks for any more, as from a notification that stayed.
    assert!(allow(dir, 5903, "100.64.0.9").is_err() && allow(dir, 5902, "100.64.0.7").is_err());
    // That was for one device: another still has to ask, and is let in beside it.
    let devices =
        || settings::load(dir).unwrap().tailscale_only[&5900].iter().map(|g| g.name.clone()).collect::<Vec<_>>();
    ask_from("100.64.0.8", 5900);
    ask(5900);
    assert_eq!(waiting(), [5900]);
    allow(dir, 5900, "100.64.0.8").unwrap();
    assert_eq!((waiting().len(), devices()), (0, vec!["100.64.0.9".to_owned(), "100.64.0.8".to_owned()]));
    set_guests(dir, 5900, Some(&["100.64.0.8".to_owned()])).unwrap();
    ask(5900);
    assert_eq!((waiting().len(), devices().len()), (1, 1));
    set_guests(dir, 5900, None).unwrap();
    assert_eq!((waiting().len(), config() == before), (0, true));
    set_ports(dir, "5902").unwrap();
    assert_eq!((config() == before, ports()), (true, [false, false, true]));
    settings::put_to_use(dir, |s| s.tailscale_routes = true).unwrap();
    assert_ne!(config(), before);
    // The kernel takes the rules for what goes through this Mac.
    assert!(set_networks(dir, "203.0.113.0/24").is_err());
    set_networks(dir, "10.99.0.0/24").unwrap();
    settings::put_to_use(dir, |s| s.tailscale_exit = true).unwrap();
    assert!(state(dir).is_ok_and(|s| matches!(s, State::Known(_))));
    assert!(dir.join(core_lib::tailscale::FOLDER).is_dir() && crate::tailscale::is_open(dir));
    // A kernel is told of a way to the relays as it starts, so there is another one only when that comes or goes.
    let id = || kernel().as_ref().map(|r| r.process.id());
    let relay = |to: &str| {
        crate::rules::change(dir, |t| core_lib::tailscale::set_relay(t, to, Some(20))).unwrap();
        assert!(state(dir).is_ok_and(|s| matches!(s, State::Known(_))));
        id().unwrap()
    };
    let first = id().unwrap();
    let mut store = Store::load(&dir.join(STORE_FILE)).unwrap();
    store.add_manual("A", "trojan://p@192.0.2.1:443#HK").unwrap();
    store.save(&dir.join(STORE_FILE)).unwrap();
    apply(dir).unwrap();
    assert_eq!(id().unwrap(), first);
    let is_later = core_lib::tailscale::takes_relay_way(&core_lib::update::installed(&binary(dir)).unwrap());
    let second = relay("PROXY");
    // A later one has it in its config.
    assert_eq!((second != first, core_lib::config::has_relay_way(&config())), (!is_later, !is_later));
    assert_eq!(String::from_utf8(config()).unwrap().contains("derp_dialer"), is_later);
    assert_eq!(relay("A / HK"), second);
    assert!((relay("") != second) != is_later && !core_lib::config::has_relay_way(&config()));
    // The port for direct connections is the kernel's then, and one that another program has keeps it from nothing.
    let udp = || std::net::UdpSocket::bind("0.0.0.0:0").unwrap();
    let free = udp().local_addr().unwrap().port();
    set_direct_port(dir, &free.to_string()).unwrap();
    std::thread::sleep(Duration::from_secs(1));
    // A later one only listens there once it is logged in, which it never is here.
    assert_eq!(std::net::UdpSocket::bind(("0.0.0.0", free)).is_ok(), is_later);
    assert!(String::from_utf8(config()).unwrap().contains(&format!("\"listen_port\": {free}")));
    let held = udp();
    set_direct_port(dir, &held.local_addr().unwrap().port().to_string()).unwrap();
    assert!(state(dir).is_ok_and(|s| matches!(s, State::Known(_))));
    assert!(set_direct_port(dir, "80").is_err());
    set_direct_port(dir, "").unwrap();
    assert!(!String::from_utf8(config()).unwrap().contains(&free.to_string()));
    // Another server has other devices.
    settings::change(dir, |s| s.tailscale_known = Some(vec!["100.64.0.9".into()])).unwrap();
    let known = || settings::load(dir).unwrap().tailscale_known;
    set_server(dir, "http://127.0.0.1:9").unwrap();
    assert!(known().is_some());
    set_server(dir, "http://127.0.0.1:19").unwrap();
    assert_eq!(known(), None);
    set_on(dir, false).unwrap();
    assert_eq!(state(dir).unwrap(), State::Off);
    assert!(!String::from_utf8(config()).unwrap().contains("TAILSCALE"));
    halt();
}
