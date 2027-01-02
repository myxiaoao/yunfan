//! From the template to the config the kernel runs with, and back when it does not take a new one.

use super::*;

/// How long an address stays before it is the one of a new network.
pub(super) const SETTLED: Duration = Duration::from_secs(5);
/// A config that is only looked at, while no kernel runs.
const CHECKED_FILE: &str = "config.check.json";
/// Other addresses this Mac has now than those the config knows, and since when.
pub(super) static MOVED: Mutex<Option<(Vec<IpAddr>, Instant)>> = Mutex::new(None);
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
    if binary(dir).exists() {
        put_in(look_at(dir, &binary(dir))?);
    } else {
        // On a new Mac a backup can come before the kernel, which will be asked as it starts.
        let (api, test) = new_addresses()?;
        render(dir, load_template(dir)?, &api, &test, &[])?;
    }
    choices::later(dir, again);
    Ok(())
}

/// Has this kernel look at the config it would start with. That goes beside the one the last kernel had: the next one
/// compares it with its own, for what is in its cache.
fn look_at(dir: &Path, binary: &Path) -> anyhow::Result<(Active, Option<u64>)> {
    let (api, test) = new_addresses()?;
    let looked_at = write_config(dir, &api, &test, CHECKED_FILE, binary);
    let _ = std::fs::remove_file(dir.join(CHECKED_FILE));
    looked_at
}

/// Why a kernel that is to take the place of this one would not take the config, if it would not. While none runs,
/// `config.json` is that of the last one, and not what the next one starts with.
pub fn refusal(dir: &Path, new: &Path) -> anyhow::Result<Option<String>> {
    let _config = lock(&CONFIG);
    if kernel().is_some() {
        return core_lib::kernel::check(new, &dir.join(CONFIG_FILE));
    }
    Ok(look_at(dir, new).err().map(|error| format!("{error:#}")))
}

/// Listens at the new addresses once this Mac has kept them for a moment: a change of the network
/// goes through a few.
pub(super) fn follow_network(dir: &Path) {
    let active = active();
    if active.shared.is_none() && active.own.is_none() {
        return;
    }
    let (near, now) = (lan::addresses(), lan::own_addresses());
    let is_same = active.shared.as_ref().is_none_or(|before| *before == near || near.is_empty())
        && active.own.as_ref().is_none_or(|before| *before == now || now.is_empty());
    let mut moved = lock(&MOVED);
    if is_same {
        *moved = None;
        return;
    }
    // A new address that the rules do not know is one by which others get past them.
    let is_exposed = active.own.as_ref().is_some_and(|before| now.iter().any(|a| !before.contains(a)));
    let since = match moved.take() {
        Some((addresses, since)) if addresses == now => since,
        _ => Instant::now(),
    };
    if since.elapsed() < SETTLED && !is_exposed {
        *moved = Some((now, since));
        return;
    }
    // It is tried again after a while when it fails.
    if !MOVING.swap(true, Ordering::Relaxed) {
        let dir = dir.to_owned();
        std::thread::spawn(move || {
            let _moving = Finally(|| MOVING.store(false, Ordering::Relaxed));
            let changed = journal::failed(&tr!("更换局域网地址失败", "Could not change the LAN address"), apply(&dir));
            if changed.is_err() {
                std::thread::sleep(SETTLED);
            }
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
    if kernel().is_none() {
        choices::later(dir, &again);
    }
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
        choose_again(wanted);
    }
    Ok(())
}

/// The change that asks for it is in use by now, and a failure no reason to take it back.
pub(super) fn choose_again(wanted: Vec<Choosing>) {
    let choose = || {
        let api = api()?;
        let groups = api.groups()?;
        // One that is no longer a member, or no longer the user's to choose, stays as the kernel has it.
        let can = |(name, member): &&Choosing| {
            groups.iter().any(|g| g.selectable && g.name == *name && g.members.contains(member))
        };
        wanted.iter().filter(can).try_for_each(|(name, member)| api.select(name, member))
    };
    let _ = journal::failed(&tr!("没有选回原来的线路", "Could not choose the earlier routes again"), choose());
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
    let result = write_config(dir, &api, &test, CONFIG_FILE, &binary(dir)).and_then(|new| {
        put_in(new);
        let now = std::fs::read(&path)?;
        if now == before {
            // A limit alone is none of the kernel's.
            relays::open(&active().ports);
            return Ok(());
        }
        journal::info(&tr!("配置有变化，内核重新加载", "The config changed; the kernel reloads it"));
        if config::has_relay_way(&now) == config::has_relay_way(&before) {
            take_over(dir, &api)
        } else {
            start_anew(dir, &api, &test)
        }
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
    let mut before = None;
    if let Some(running) = kernel().as_mut() {
        before = running.monitor.take();
        running.process.reload()?;
    }
    wait_until_ready(api, Some((dir, from))).inspect_err(|error| {
        // It counts on from where it was, which a new monitor would take for new traffic.
        if let Some(running) = kernel().as_mut().filter(|_| error.is::<Refused>()) {
            running.monitor = before;
        }
    })?;
    crate::tailscale::connects();
    Ok(())
}

/// Has another kernel use the config, for what one is only told of as it starts.
fn start_anew(dir: &Path, api: &Api, test: &TestEntry) -> anyhow::Result<()> {
    let old = kernel().take();
    // It waits for the end, by which the ports are free again.
    drop(old);
    spawn(dir, api.clone(), test.clone())?;
    settings::forget_names(dir);
    Ok(())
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
    settings::forget_names(dir);
    journal::info(&tr!("内核用原来的配置重新启动了", "The kernel started again with the config before"));
    Ok(())
}

/// Whether this template would end all connections, as the kernel would have to load its config anew.
pub fn closes_connections(dir: &Path, wanted: &Value) -> anyhow::Result<bool> {
    let Some((api, test)) = addresses() else { return Ok(false) };
    let config = render(dir, wanted.clone(), &api, &test, &active().skipped)?;
    Ok(config != std::fs::read(dir.join(CONFIG_FILE))?)
}

/// The config this template makes, without asking the kernel.
fn render(dir: &Path, template: Value, api: &Api, test: &TestEntry, skipped: &[Skipped]) -> anyhow::Result<Vec<u8>> {
    let store = Store::load(&dir.join(STORE_FILE))?;
    let rendered = with_facts(dir, api, test, &binary(dir), |facts, _| {
        draft::draft(template, facts, relays::inner)?.render(&store.subscriptions, skipped)
    })?;
    Ok(rendered.1)
}

/// Refuses rules the kernel could not read, without putting them to use.
pub fn check_rules(dir: &Path, template: &Value) -> anyhow::Result<()> {
    let _config = lock(&CONFIG);
    slots::arrange(&mut template.clone(), dir, None)?.check(dir, &binary(dir))
}

/// Calls `f` with what a config takes from the settings and this Mac now, and with the router that it is to
/// ask, as [`Active`] has it. `binary` is the kernel it is for.
fn with_facts<R>(
    dir: &Path,
    api: &Api,
    test: &TestEntry,
    binary: &Path,
    f: impl FnOnce(&Facts, Option<Option<IpAddr>>) -> anyhow::Result<R>,
) -> anyhow::Result<R> {
    let settings = settings::load(dir)?;
    let router = (settings.tun && settings.public_dns).then(system_dns::of_network);
    let running = kernel().is_some().then(active);
    let config = running.as_ref().and_then(|_| std::fs::read(dir.join(CONFIG_FILE)).ok());
    let config: Option<Value> = config.and_then(|bytes| serde_json::from_slice(&bytes).ok());
    // The same port as before, or the config would be another one.
    let port = || match config.as_ref().and_then(tailscale::port) {
        Some(port) => Ok(port),
        None => TcpListener::bind("127.0.0.1:0")?.local_addr().map(|a| a.port()),
    };
    let is_in = settings.tailscale && crate::tailscale::is_open(dir);
    let own = lan::own_addresses();
    let tailnet = is_in.then(port).transpose()?.map(|port| Tailnet {
        server: &settings.tailscale_server,
        routes: settings.tailscale_routes,
        ports: &settings.tailscale_ports,
        only: &settings.tailscale_only,
        networks: &settings.tailscale_networks,
        is_exit: settings.tailscale_exit,
        own: &own,
        direct_port: settings.tailscale_direct_port,
        port,
        takes_relay_way: core_lib::update::installed(binary).is_ok_and(|v| tailscale::takes_relay_way(&v)),
    });
    let facts = Facts {
        dir,
        now: now(),
        tun: settings.tun.then(|| Tun { block_ipv6: settings.block_ipv6, router: router.flatten() }),
        share: settings.share,
        login: settings.login.as_ref(),
        tailnet,
        addresses: &lan::addresses(),
        places: &services::places(dir),
        api,
        test,
        running: running.as_ref().map(|active| &active.slots),
    };
    f(&facts, router)
}

/// Writes the config to this `file` and all its files, once `binary` takes them. `put_in` then takes over what there is to know of it.
pub(super) fn write_config(
    dir: &Path,
    api: &Api,
    test: &TestEntry,
    file: &str,
    binary: &Path,
) -> anyhow::Result<(Active, Option<u64>)> {
    gateway::note_settings(dir);
    let store = Store::load(&dir.join(STORE_FILE))?;
    with_facts(dir, api, test, binary, |facts, router| {
        let draft = draft::draft(load_template(dir)?, facts, relays::inner)?;
        let before =
            std::fs::read(dir.join(CONFIG_FILE)).ok().and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
        let (built, skipped) = draft.write(binary, &store.subscriptions, &dir.join(file))?;
        if before.is_some_and(|before| before["dns"] != built.config["dns"]) {
            ASKS_OTHERS.store(true, Ordering::Relaxed);
        }
        let rest = built.config["route"]["final"].as_str().unwrap_or(networks::MAIN).to_owned();
        let all = draft.global.filter(|all| !all.is_empty()).unwrap_or_else(|| rest.clone());
        let active = Active {
            rules: built.config["route"]["rules"].as_array().cloned().unwrap_or_default(),
            nodes: Nodes::of(built),
            skipped,
            slots: draft.slots,
            main: (rest, all),
            policies: draft.policies,
            ports: draft.ports,
            router,
            shared: (facts.share != Share::Off).then(|| facts.addresses.to_vec()),
            own: facts.tailnet.filter(|t| t.is_exit || !t.networks.is_empty()).map(|t| t.own.to_vec()),
        };
        Ok((active, draft.next_end))
    })
}

pub(super) fn put_in((active, next_end): (Active, Option<u64>)) {
    relays::release(&active.ports);
    if self::active().nodes.print != active.nodes.print {
        probe::forget_no_address();
    }
    *lock(&NEXT_END) = next_end;
    *lock(&ACTIVE) = Arc::new(active);
}

/// The user's `template.json`, or the one that comes with the app: the fastest node for everything but the local
/// network and mainland China, and a group to choose in for each of the services many people use.
pub fn load_template(dir: &Path) -> anyhow::Result<Value> {
    let mut template: Value = match std::fs::read(dir.join(TEMPLATE_FILE)) {
        Ok(bytes) => {
            serde_json::from_slice(&bytes).context(tr!("template.json 格式错误", "template.json is damaged"))?
        }
        Err(e) if e.kind() == ErrorKind::NotFound => shipped()?,
        Err(e) => return Err(e).context(tr!("无法读取 template.json", "Could not read template.json")),
    };
    // Those from before the app wrote them so itself.
    rules::lower_domains(&mut template);
    Ok(template)
}

/// The template that comes with the app, with what it says of the rules in the language of the user. The names of
/// the policy groups stay: the kernel remembers by them what was chosen.
pub fn shipped() -> anyhow::Result<Value> {
    let mut template: Value = serde_json::from_str(include_str!("../template.json"))?;
    if !core_lib::language::is_english() {
        return Ok(template);
    }
    in_english(&mut template, &serde_json::from_str(include_str!("../template.en.json"))?);
    Ok(template)
}

pub(super) fn in_english(template: &mut Value, english: &HashMap<String, String>) {
    let say = |text: &str| english.get(text).cloned().unwrap_or_else(|| text.to_owned());
    for rule in template["route"]["rules"].as_array_mut().into_iter().flatten() {
        for key in ["note", "group"] {
            if let Some(text) = rule[key].as_str().map(say) {
                rule[key] = text.into();
            }
        }
    }
    for name in template["paused_groups"].as_array_mut().into_iter().flatten() {
        *name = say(name.as_str().unwrap_or_default()).into();
    }
    let details = template["rule_groups"].as_object().cloned().unwrap_or_default().into_iter();
    let details = details.map(|(name, detail)| (say(&name), say(detail.as_str().unwrap_or_default()).into()));
    template["rule_groups"] = Value::Object(details.collect());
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
