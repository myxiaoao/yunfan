//! From the template to the config the kernel runs with, and back when it does not take a new one.

use super::*;

/// How long an address stays before it is the one of a new network.
pub(super) const SETTLED: Duration = Duration::from_secs(5);
/// Other addresses this Mac has now than those it shares, and since when.
pub(super) static MOVED: Mutex<Option<(Vec<Ipv4Addr>, Instant)>> = Mutex::new(None);
/// Whether a thread puts those to use.
pub(super) static MOVING: AtomicBool = AtomicBool::new(false);

/// Checks and uses a changed template. The caller restores the old one after an error. `again` is that of
/// [`apply_choosing`].
pub fn apply_template(dir: &Path, again: impl Fn(&Group) -> Option<Choosing>) -> anyhow::Result<()> {
    if api().is_ok() {
        return apply_choosing(dir, again);
    }
    let config = lock(&CONFIG);
    // One that was starting has read the template before.
    if kernel().is_some() {
        drop(config);
        return apply_choosing(dir, again);
    }
    let (api, test) = new_addresses()?;
    write_config(dir, &api, &test).map(put_in)
}

/// Listens at the new addresses once this Mac has kept them for a moment: a change of the network
/// goes through a few.
pub(super) fn follow_network(dir: &Path) {
    let Some(before) = active().shared.clone() else { return };
    let now = lan::addresses();
    let mut moved = lock(&MOVED);
    if now == before || now.is_empty() {
        *moved = None;
        return;
    }
    let since = match moved.take() {
        Some((addresses, since)) if addresses == now => since,
        _ => Instant::now(),
    };
    if since.elapsed() < SETTLED {
        *moved = Some((now, since));
        return;
    }
    // It is tried again after a while when it fails.
    if !MOVING.swap(true, Ordering::Relaxed) {
        let dir = dir.to_owned();
        std::thread::spawn(move || {
            let _ = journal::failed(&tr!("更换局域网地址失败", "Could not change the LAN address"), apply(&dir));
            MOVING.store(false, Ordering::Relaxed);
        });
    }
}

/// Asks the router of another network for the names there. It takes a while to look.
pub fn follow_router(dir: &Path) -> anyhow::Result<()> {
    let known = active().router;
    if known.is_some_and(|known| system_dns::of_network() != known) { apply(dir) } else { Ok(()) }
}

/// Puts what changed to use. A config that comes out the same leaves the kernel, and with it the
/// open connections, alone: the kernel reads changed rules by itself.
pub fn apply(dir: &Path) -> anyhow::Result<()> {
    apply_choosing(dir, |_| None)
}

/// A group and the member it is to use.
pub type Choosing = (String, String);

/// The same for a change that has the kernel forget what some groups use: it remembers that by the names of
/// both, and goes back to what a group used before it was without a member. For a group as it was before,
/// `again` says what is to be chosen again. The others stay as the kernel has them, so a node that went is
/// used again once it is back.
pub fn apply_choosing(dir: &Path, again: impl Fn(&Group) -> Option<Choosing>) -> anyhow::Result<()> {
    let before = api().and_then(|a| a.groups()).unwrap_or_default();
    let (mut wanted, mut chosen) = (vec![], vec![]);
    for group in before.into_iter().filter(|g| g.selectable) {
        match again(&group) {
            Some(choosing) => wanted.push(choosing),
            None => chosen.push(group),
        }
    }
    let chosen = chosen_nodes(chosen);
    reload(dir)?;
    note_lost(chosen);
    if !wanted.is_empty() {
        // The change is in use by now, and no reason to take it back.
        let result = choose_again(wanted);
        let _ = journal::failed(&tr!("没有选回原来的线路", "Could not choose the earlier routes again"), result);
    }
    Ok(())
}

fn choose_again(wanted: Vec<Choosing>) -> anyhow::Result<()> {
    let api = api()?;
    let groups = api.groups()?;
    // One that is no longer a member, or no longer the user's to choose, stays as the kernel has it.
    let can = |(name, member): &&Choosing| {
        groups.iter().any(|g| g.selectable && g.name == *name && g.members.contains(member))
    };
    wanted.iter().filter(can).try_for_each(|(name, member)| api.select(name, member))
}

/// Puts the config to use, or leaves all as it was when the kernel does not take it.
pub(super) fn reload(dir: &Path) -> anyhow::Result<()> {
    let _config = lock(&CONFIG);
    // All the way: a kernel that ends over the config is there again before anybody misses it.
    replacing(|| load_anew(dir))
}

pub(super) fn load_anew(dir: &Path) -> anyhow::Result<()> {
    let Some((api, test)) = addresses() else { return Ok(()) };
    let path = dir.join(CONFIG_FILE);
    let (before, was, next_end) = (std::fs::read(&path)?, active(), *lock(&NEXT_END));
    let result = write_config(dir, &api, &test).and_then(|new| {
        put_in(new);
        if std::fs::read(&path)? == before {
            // A limit alone is none of the kernel's.
            relays::open(&active().ports);
            return Ok(());
        }
        journal::info(&tr!("配置有变化，内核重新加载", "The config changed; the kernel reloads it"));
        take_over(dir, &api)
    });
    result.or_else(|error| {
        let is_same = std::fs::read(&path).is_ok_and(|now| now == before);
        // One that refused the config before it let go of the old one still has that.
        let still_runs = kernel().is_some() && (is_same || error.is::<Refused>());
        lock(&ACTIVE).clone_from(&was);
        *lock(&NEXT_END) = next_end;
        let back = write_private(&path, &before).and_then(|()| was.slots.publish(dir)).and_then(|()| {
            if still_runs {
                relays::open(&was.ports);
                return Ok(());
            }
            bring_back(dir, api, test)
        });
        let _ = journal::failed(&tr!("没有回到原来的配置", "Could not go back to the config before"), back);
        journal::failed(&tr!("重新加载失败", "Reload failed"), Err(error))
    })
}

pub(super) fn addresses() -> Option<(Api, TestEntry)> {
    kernel().as_ref().map(|r| (r.api.clone(), r.test.clone()))
}

/// Has the running kernel read the config again.
pub(super) fn take_over(dir: &Path, api: &Api) -> anyhow::Result<()> {
    let from = core_lib::log::size(dir);
    if let Some(running) = kernel().as_mut() {
        running.monitor = None;
        running.process.reload()?;
    }
    wait_until_ready(api, Some((dir, from)))
}

/// Uses the config before again, with a new kernel when the one there was has ended over the other.
pub(super) fn bring_back(dir: &Path, api: Api, test: TestEntry) -> anyhow::Result<()> {
    if kernel().is_some() {
        return take_over(dir, &api);
    }
    if !WANTED.load(Ordering::Relaxed) {
        return Ok(());
    }
    spawn(dir, api, test)?;
    journal::info(&tr!("内核用原来的配置重新启动了", "The kernel started again with the config before"));
    Ok(())
}

/// Whether this template would end all connections, as the kernel would have to load its config anew.
pub fn closes_connections(dir: &Path, wanted: &Value) -> anyhow::Result<bool> {
    let Some((api, test)) = addresses() else { return Ok(false) };
    let store = Store::load(&dir.join(STORE_FILE))?;
    let draft = draft(dir, wanted.clone(), &api)?;
    let (_, config) = core_lib::kernel::render(&draft.template, &store.subscriptions, &active().skipped, Some(&test))?;
    Ok(config != std::fs::read(dir.join(CONFIG_FILE))?)
}

/// Refuses rules the kernel could not read, without putting them to use.
pub fn check_rules(dir: &Path, template: &Value) -> anyhow::Result<()> {
    let _config = lock(&CONFIG);
    slots::arrange(&mut template.clone(), dir, None)?.check(dir, &binary(dir))
}

/// A template that is ready to become a config, and what it says of that.
pub(super) struct Draft {
    template: Value,
    slots: Slots,
    /// All but what comes with the nodes.
    active: Active,
    next_end: Option<u64>,
}

pub(super) fn draft(dir: &Path, mut template: Value, api: &Api) -> anyhow::Result<Draft> {
    let next_end = rules::next_end(&template);
    // They stay in the template until they are taken out there, and count no more.
    rules::expire(&mut template, now())?;
    let mut active = Active { policies: groups::list(&template), ..Active::default() };
    fill(dir, &mut template, api, &mut active)?;
    relays::step_back(&mut template)?;
    active.ports = ports::list(&template);
    active.main.1 = rules::global(&template).unwrap_or_default();
    let config = dir.join(CONFIG_FILE);
    let in_use = kernel().is_some().then(|| std::fs::read(&config).ok()).flatten();
    let in_use: Option<Value> = in_use.and_then(|bytes| serde_json::from_slice(&bytes).ok());
    let slots = slots::arrange(&mut template, dir, in_use.as_ref())?;
    Ok(Draft { template, slots, active, next_end })
}

/// Writes the config and all its files. `put_in` then takes over what there is to know of it.
pub(super) fn write_config(dir: &Path, api: &Api, test: &TestEntry) -> anyhow::Result<(Active, Option<u64>)> {
    gateway::note_settings(dir);
    let store = Store::load(&dir.join(STORE_FILE))?;
    let Draft { template, slots, mut active, next_end } = draft(dir, load_template(dir)?, api)?;
    slots.check(dir, &binary(dir))?;
    slots.prepare(dir)?;
    let (built, skipped) = core_lib::kernel::write_config(
        &binary(dir),
        &template,
        &store.subscriptions,
        Some(test),
        &dir.join(CONFIG_FILE),
    )?;
    slots.publish(dir)?;
    let rest = built.config["route"]["final"].as_str().unwrap_or(networks::MAIN).to_owned();
    let all = Some(active.main.1).filter(|all| !all.is_empty());
    active.main = (rest.clone(), all.unwrap_or(rest));
    active.rules = built.config["route"]["rules"].as_array().cloned().unwrap_or_default();
    (active.nodes, active.skipped, active.slots) = (Nodes::of(built), skipped, slots);
    Ok((active, next_end))
}

pub(super) fn put_in((active, next_end): (Active, Option<u64>)) {
    relays::release(&active.ports);
    *lock(&NEXT_END) = next_end;
    *lock(&ACTIVE) = Arc::new(active);
}

/// The user's `template.json`, or the one that comes with the app: the fastest node for everything but
/// the local network and mainland China.
pub fn load_template(dir: &Path) -> anyhow::Result<Value> {
    Ok(match std::fs::read(dir.join(TEMPLATE_FILE)) {
        Ok(bytes) => {
            serde_json::from_slice(&bytes).context(tr!("template.json 格式错误", "template.json is damaged"))?
        }
        Err(e) if e.kind() == ErrorKind::NotFound => serde_json::from_str(include_str!("../template.json"))?,
        Err(e) => return Err(e).context(tr!("无法读取 template.json", "Could not read template.json")),
    })
}

/// Whether what no rule takes still goes the way that came with the app, through a group nobody changed.
pub fn has_shipped_main_way(template: &Value) -> bool {
    let shipped: Value = serde_json::from_str(include_str!("../template.json")).unwrap_or_default();
    let main = |t: &Value| {
        let last = t["route"]["final"].clone();
        t["outbounds"].as_array().into_iter().flatten().find(|o| o["tag"] == last).cloned()
    };
    main(template).is_some() && main(template) == main(&shipped)
}

/// Puts what the settings and this Mac add into a template, and notes it in `active`.
pub(super) fn fill(dir: &Path, template: &mut Value, api: &Api, active: &mut Active) -> anyhow::Result<()> {
    // The log page needs the times, and what each connection matched.
    template["log"] = json!({ "level": "info", "timestamp": true });
    rule_groups::leave_out_paused(template)?;
    rules::add_modes(template)?;
    rule_sets::use_files(template, dir);
    groups::place(template, &services::places(dir));
    let settings = settings::load(dir)?;
    if !settings.tun {
        config::remove_tun(template);
    } else {
        if settings.block_ipv6 {
            config::block_ipv6(template);
        }
        if settings.public_dns {
            let router = system_dns::of_network();
            if let Some(router) = router {
                config::ask_router(template, router);
            }
            active.router = Some(router);
        }
    }
    let addresses = lan::addresses();
    lan::share(template, settings.share, &addresses, settings.login.as_ref());
    active.shared = (settings.share != Share::Off).then_some(addresses);
    template["experimental"] = json!({
        "clash_api": { "external_controller": format!("127.0.0.1:{}", api.port), "secret": api.secret },
        "cache_file": { "enabled": true, "path": CACHE_FILE, "store_fakeip": true },
    });
    Ok(())
}
