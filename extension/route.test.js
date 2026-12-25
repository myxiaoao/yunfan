// Run with `node --test extension`.
import assert from "node:assert/strict";
import { beforeEach, test } from "node:test";
import { exit, isPort, obstacle, saved, turnOff, turnOn } from "./route.js";

let state;

/** A browser that notes what it is told. */
beforeEach(() => {
  state = { stored: {}, proxy: null, calls: null, badge: "", control: "controllable_by_this_extension" };
  globalThis.chrome = {
    storage: { local: { get: async () => state.stored, set: async (part) => Object.assign(state.stored, part) } },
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

test("sends all through the port, and calls too", async () => {
  await turnOn(7901);
  assert.equal(state.proxy.mode, "fixed_servers");
  assert.deepEqual(state.proxy.rules.singleProxy, { scheme: "socks5", host: "127.0.0.1", port: 7901 });
  assert.equal(state.calls, "disable_non_proxied_udp");
  assert.equal(state.badge, "7901");
  assert.deepEqual(await saved(), { port: 7901, on: true });
});

test("leaves nothing behind when it is off", async () => {
  await turnOn(7901);
  await turnOff();
  assert.deepEqual([state.proxy, state.calls, state.badge], [null, null, ""]);
  assert.deepEqual(await saved(), { port: 7901, on: false });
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
  assert.match(await obstacle(), /另一个扩展/);
});

test("reads where it comes out", async () => {
  globalThis.fetch = async () => new Response("fl=1\nip=203.0.113.7\nloc=JP\n");
  assert.deepEqual(await exit(), { ip: "203.0.113.7", country: "JP" });
  globalThis.fetch = async () => new Response("<html>");
  await assert.rejects(exit());
});
