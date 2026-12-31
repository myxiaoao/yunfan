// Run with `node --test extension`.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { beforeEach, mock, test } from "node:test";
import { exit, isPort, obstacle, saved, turnOff, turnOn } from "./route.js";

const read = async (locale) => JSON.parse(await readFile(new URL(`_locales/${locale}/messages.json`, import.meta.url)));
const messages = { en: await read("en"), zh: await read("zh_CN") };
let state;

/** A browser that notes what it is told. */
beforeEach(() => {
  state = {
    stored: {},
    session: {},
    proxy: null,
    calls: null,
    badge: "",
    control: "controllable_by_this_extension",
    lasting: [],
    passing: [],
    alarm: false,
    reloaded: [],
  };
  const replace = (list, { removeRuleIds, addRules }) => [...list.filter((r) => !removeRuleIds.includes(r.id)), ...addRules];
  globalThis.chrome = {
    i18n: { getMessage: (key) => messages.en[key]?.message ?? "" },
    storage: {
      local: { get: async () => state.stored, set: async (part) => Object.assign(state.stored, part) },
      session: { get: async () => state.session, set: async (part) => Object.assign(state.session, part) },
    },
    declarativeNetRequest: {
      updateDynamicRules: async (change) => (state.lasting = replace(state.lasting, change)),
      updateSessionRules: async (change) => (state.passing = replace(state.passing, change)),
    },
    alarms: {
      create: async () => (state.alarm = true),
      clear: async () => (state.alarm = false),
      onAlarm: { addListener: (f) => (state.onAlarm = f) },
    },
    runtime: { onStartup: { addListener: (f) => (state.onStartup = f) }, onInstalled: { addListener: () => {} } },
    webNavigation: { onErrorOccurred: { addListener: (f) => (state.onError = f) } },
    tabs: { reload: async (id) => state.reloaded.push(id) },
    proxy: {
      settings: {
        get: async () => ({ levelOfControl: state.control }),
        set: async ({ value }) => (state.proxy = value),
        clear: async () => (state.proxy = null),
      },
    },
    privacy: {
      network: {
        webRTCIPHandlingPolicy: {
          set: async ({ value }) => (state.calls = value),
          clear: async () => (state.calls = null),
        },
      },
    },
    action: { setBadgeBackgroundColor: async () => {}, setBadgeText: async ({ text }) => (state.badge = text) },
  };
});

test("has the same texts in both languages, and all it asks for", async () => {
  assert.deepEqual(Object.keys(messages.en), Object.keys(messages.zh));
  const files = ["manifest.json", "popup.html", "popup.js", "guard.js", "route.js"];
  const text = (await Promise.all(files.map((name) => readFile(new URL(name, import.meta.url), "utf8")))).join("\n");
  const asked = [...text.matchAll(/(?:\bsay\("|data-text="|__MSG_)(\w+?)(?:"|__)/g)].map((found) => found[1]);
  assert.deepEqual([...new Set(asked)].sort(), Object.keys(messages.en).sort());
});

test("sends all through the port, and calls too", async () => {
  await turnOn(7901);
  assert.equal(state.proxy.mode, "fixed_servers");
  assert.deepEqual(state.proxy.rules.singleProxy, { scheme: "socks5", host: "127.0.0.1", port: 7901 });
  assert.equal(state.calls, "disable_non_proxied_udp");
  assert.deepEqual(await saved(), { port: 7901, on: true, country: "" });
});

test("leaves nothing behind when it is off", async () => {
  await turnOn(7901);
  await turnOff();
  assert.deepEqual([state.proxy, state.calls], [null, null]);
  assert.deepEqual(await saved(), { port: 7901, on: false, country: "" });
});

test("refuses what is no port", async () => {
  for (const port of [80, 70000, NaN, 7901.5]) {
    assert.equal(isPort(port), false);
    await assert.rejects(turnOn(port));
  }
  assert.equal(state.proxy, null);
});

test("says who else has the proxy", async () => {
  assert.equal(await obstacle(), "");
  state.control = "controlled_by_other_extensions";
  assert.match(await obstacle(), /Another extension/);
});

test("reads where it comes out", async () => {
  globalThis.fetch = async () => new Response("fl=1\nip=203.0.113.7\nloc=JP\n");
  assert.deepEqual(await exit(), { ip: "203.0.113.7", country: "JP" });
  globalThis.fetch = async () => new Response("<html>");
  await assert.rejects(exit());
});

/** Pages open when nothing blocks them, or something of more weight lets them through. */
const isOpen = () => state.lasting.length === 0 || state.passing.length > 0;
const comesOutIn = (country) => (globalThis.fetch = async () => new Response(`ip=203.0.113.7\nloc=${country}\n`));

test("opens pages only from the chosen country", async () => {
  // The module takes the browser's functions as it loads.
  const { check, goThrough, listen, setCountry } = await import("./guard.js?guard");
  listen();
  comesOutIn("US");
  await turnOn(7901);
  assert.equal((await check()).country, "US");
  assert.deepEqual([isOpen(), state.alarm, state.badge], [true, false, "7901"]);

  assert.equal((await setCountry("US")).isWrong, false);
  assert.deepEqual([isOpen(), state.lasting.length > 0, state.alarm], [true, true, true]);

  // The exit moves: pages stop, and those that were tried come back with it.
  comesOutIn("JP");
  await state.onAlarm();
  assert.deepEqual([isOpen(), state.badge], [false, "Off"]);
  await state.onError({ tabId: 5, frameId: 0, error: "net::ERR_BLOCKED_BY_CLIENT" });
  await state.onError({ tabId: 6, frameId: 0, error: "net::ERR_TIMED_OUT" });
  await state.onError({ tabId: 7, frameId: 3, error: "net::ERR_BLOCKED_BY_CLIENT" });
  comesOutIn("US");
  await state.onAlarm();
  assert.deepEqual([isOpen(), state.badge, state.reloaded], [true, "7901", [5]]);

  // Another port may come out elsewhere, so nothing opens before that is known.
  await goThrough(7902);
  assert.deepEqual([isOpen(), state.proxy.rules.singleProxy.port], [false, 7902]);
  await goThrough(7901);
  await check();
  assert.equal(isOpen(), true);

  // A browser that starts has forgotten the pass, so nothing opens before the check.
  state.passing = [];
  assert.equal(isOpen(), false);
  mock.timers.enable({ apis: ["setTimeout"] });
  globalThis.fetch = async () => Promise.reject(new Error("no network"));
  const failing = check();
  for (let i = 0; i < 20; i++) await Promise.resolve();
  mock.timers.runAll();
  assert.equal(await failing, null);
  mock.timers.reset();
  assert.equal(isOpen(), false);

  // Without the port or the wish there is nothing to guard, though nothing answers yet.
  await turnOff();
  let answer;
  globalThis.fetch = () => new Promise((_, fail) => (answer = fail));
  const waiting = check();
  for (let i = 0; i < 20; i++) await Promise.resolve();
  assert.deepEqual([isOpen(), state.lasting, state.alarm, state.badge], [true, [], false, ""]);
  mock.timers.enable({ apis: ["setTimeout"] });
  answer(new Error("no network"));
  comesOutIn("JP");
  for (let i = 0; i < 20; i++) await Promise.resolve();
  mock.timers.runAll();
  await waiting;
  mock.timers.reset();
  comesOutIn("JP");
  await check();
  assert.deepEqual([isOpen(), state.lasting, state.alarm, state.badge], [true, [], false, ""]);
});

test("asks where it comes out as the browser starts only with a country to keep to", async () => {
  const { listen, setCountry } = await import("./guard.js?start");
  listen();
  let asked = 0;
  globalThis.fetch = async () => (asked++, new Response("ip=203.0.113.7\nloc=US\n"));
  await state.onStartup();
  await turnOn(7901);
  await state.onStartup();
  assert.deepEqual([asked, isOpen(), state.badge], [0, true, "7901"]);
  await setCountry("US");
  await state.onStartup();
  assert.deepEqual([asked, isOpen()], [2, true]);
});

test("opens nothing for a look at the port before", async () => {
  const { check, goThrough, setCountry } = await import("./guard.js?race");
  comesOutIn("US");
  await turnOn(7901);
  await setCountry("US");
  let answer;
  globalThis.fetch = () => new Promise((done) => (answer = done));
  const slow = check();
  for (let i = 0; i < 20; i++) await Promise.resolve();
  comesOutIn("JP");
  await goThrough(7902);
  assert.equal((await check()).isWrong, true);
  answer(new Response("ip=203.0.113.7\nloc=US\n"));
  // It tells what is there now.
  assert.deepEqual([(await slow).country, isOpen(), state.badge], ["JP", false, "Off"]);
});

test("looks again when the popup closed before its look was done", async () => {
  const { setCountry } = await import("./guard.js?closed");
  await turnOn(7901);
  await chrome.alarms.clear("exit");
  globalThis.fetch = () => new Promise(() => {});
  void setCountry("US");
  for (let i = 0; i < 40; i++) await Promise.resolve();
  assert.deepEqual([isOpen(), state.alarm], [false, true]);
});

test("takes only addresses of the local network for local", async () => {
  const { LOCAL } = await import("./guard.js?guard");
  const isLocal = (url) => LOCAL.some((filter) => new RegExp(filter).test(url));
  for (const url of ["http://localhost:3000/", "http://127.0.0.1/x", "https://10.0.0.8", "ws://192.168.1.1:80/", "http://172.31.0.1/", "http://169.254.1.2/", "http://router/", "http://my-nas:5000/x"])
    assert.ok(isLocal(url), url);
  for (const url of ["https://10.example.com/", "https://localhost.example.com/", "http://127.0.0.1.example.com/", "http://172.32.0.1/", "https://10.0.0.1:x@site.example/", "https://10.0.0.1@site.example/", "https://router:80@site.example/", "https://site.example/router/"])
    assert.ok(!isLocal(url), url);
});
