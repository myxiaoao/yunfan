// The UI over stand-ins for the Rust side, which has tests of its own.
import type { Group, SettingsState, Subscription } from "app-native";
import { expect, open, test } from "nsh/test";

const connection = { host: "a.example:443", process: "curl", node: "HK", rule: "final", upload: 0, download: 2048 };

/** What the Rust side holds in a test, and a stand-in for it. */
function backend() {
  const state = {
    groups: [
      { name: "PROXY", selectable: true, now: "NODE", members: [{ name: "NODE" }, { name: "DIRECT" }] },
      { name: "NODE", selectable: true, now: "A / HK", members: [{ name: "A / HK" }, { name: "A / JP" }] },
      { name: "AUTO", selectable: false, now: "A / HK", members: [{ name: "A / HK" }] },
    ] as Group[],
    subscriptions: [
      {
        id: "1",
        name: "A",
        host: "a.example",
        enabled: true,
        interval: 1440,
        used: 1024,
        total: 2048,
        nodes: [
          { name: "HK", protocol: "vless" },
          { name: "旧节点", protocol: "ssr", issue: "不支持 ssr 协议" },
        ],
      },
    ] as Subscription[],
    settings: { tun: false, autoStart: false, authorized: false } as SettingsState,
    /** The kernel's starts and stops. */
    calls: [] as string[],
    openAtLogin: false,
    denied: false,
    poll: (): unknown => ({ upload: 10, download: 4096, connections: [connection] }),
  };
  const find = (id: string) => state.subscriptions.find((s) => s.id === id)!;
  const native = {
    "Kernel.start": () => void state.calls.push(state.settings.tun ? "start tun" : "start"),
    "Kernel.stop": () => void state.calls.push("stop"),
    "Kernel.cleanUp": () => void state.calls.push("clean up"),
    "Kernel.poll": () => state.poll(),
    "Kernel.groups": () => state.groups,
    "Kernel.select": (group: string, now: string) => {
      state.groups = state.groups.map((g) => (g.name === group ? { ...g, now } : g));
    },
    "Kernel.test": (group: string) => {
      state.groups = state.groups.map((g) =>
        g.name === group ? { ...g, members: g.members.map((m, i) => ({ ...m, delay: 100 + i })) } : g,
      );
    },
    "Settings.get": () => ({ ...state.settings }),
    "Settings.setTun": (on: boolean) => {
      state.settings.tun = on;
    },
    "Settings.setAutoStart": (on: boolean) => {
      state.settings.autoStart = on;
    },
    "Settings.authorize": () => {
      if (state.denied) throw new Error("已取消授权");
      state.settings.authorized = true;
    },
    "Subscriptions.list": () => state.subscriptions.map((s) => ({ ...s })),
    "Subscriptions.add": (name: string, url: string) => {
      if (!url.startsWith("https://")) throw new Error("订阅链接应以 http:// 或 https:// 开头");
      state.subscriptions.push({ id: "2", name, host: "b.example", enabled: true, nodes: [], error: "连接超时" });
    },
    "Subscriptions.remove": (id: string) => {
      state.subscriptions = state.subscriptions.filter((s) => s.id !== id);
    },
    "Subscriptions.setEnabled": (id: string, enabled: boolean) => {
      find(id).enabled = enabled;
    },
  };
  const desktop = {
    "Application.launchAtLogin": () => state.openAtLogin,
    "Application.setLaunchAtLogin": (on: boolean) => {
      state.openAtLogin = on;
    },
  };
  return { state, options: { platform: "macos", width: 960, height: 640, modules: { "app-native": native, "nsh/desktop": desktop } } as const };
}

test("starts, shows connections, stops", async () => {
  const app = await open("./src/Preview.tsx", backend().options);
  await app.press("id:page-connections");
  await app.press("id:toggle");
  await app.waitFor("text:a.example:443");
  expect(app.texts()).toContain("运行中");
  expect(app.texts()).toContain("2.0 KB/s");
  expect(app.texts()).toContain("1 个连接 · 下载 4.0 KB · 上传 10 B");
  await app.press("id:toggle");
  await app.waitFor("text:未运行");
  expect(app.texts()).not.toContain("a.example:443");
});

test("says why the kernel ended", async () => {
  const { state, options } = backend();
  state.poll = () => {
    throw new Error("端口被占用");
  };
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.waitFor("text:内核出错：端口被占用");
});

test("chooses a node and tests delays", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  expect(app.texts()).toContain("启动内核后可以查看和切换节点");
  await app.press("id:toggle");
  await app.waitFor("text:A / JP");
  await app.press("id:member-A / JP");
  expect(state.groups[1]!.now).toBe("A / JP");
  await app.press("id:test-NODE");
  await app.waitFor("text:101 ms");
});

test("shows, adds, disables and removes subscriptions", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-subscriptions");
  await app.waitFor("text:2 个节点（1 个不可用） · 已用 1.0 KB / 2.0 KB · 从未更新成功");
  await app.press("id:nodes-A");
  await app.waitFor("text:不支持 ssr 协议");

  await app.type("id:add-name", "B");
  await app.type("id:add-url", "b.example");
  await app.press("id:add");
  await app.waitFor("text:订阅链接应以 http:// 或 https:// 开头");
  await app.clear("id:add-url");
  await app.type("id:add-url", "https://b.example/token");
  await app.press("id:add");
  await app.waitFor("text:下载失败：连接超时");

  await app.press("id:enable-A");
  await app.waitFor("text:b.example");
  expect(state.subscriptions[0]!.enabled).toBe(false);
  await app.press("id:remove-A");
  await app.press("id:confirm-A");
  await app.waitUntil(() => !app.texts().includes("a.example"));
  expect(state.subscriptions.length).toBe(1);
});

test("turning the TUN on asks for permission first", async () => {
  const { state, options } = backend();
  state.denied = true;
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.waitFor("text:运行中");
  await app.press("id:page-settings");
  await app.press("id:tun");
  await app.waitFor("text:已取消授权");
  expect(state.settings.tun).toBe(false);
  expect(state.calls).toEqual(["clean up", "start"]);

  state.denied = false;
  await app.press("id:tun");
  await app.waitFor("text:已授权");
  await app.waitUntil(() => state.calls.length === 4);
  expect(state.calls).toEqual(["clean up", "start", "stop", "start tun"]);
});

test("starts the kernel with the app when set so", async () => {
  const { state, options } = backend();
  state.settings.autoStart = true;
  const app = await open("./src/Preview.tsx", options);
  await app.waitFor("text:运行中");
  expect(state.calls).toEqual(["clean up", "start"]);
});

test("opens at login when set so", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-settings");
  await app.press("id:open-at-login");
  await app.waitUntil(() => state.openAtLogin);
});
