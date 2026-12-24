// The UI over stand-ins for the Rust side, which has tests of its own.
import type { Connection, Group, KernelOptions, LogLine, Rule, SettingsState, Subscription, UpdateState } from "app-native";
import { expect, open, test } from "nsh/test";

const connection: Connection = {
  id: "c1",
  host: "a.example:443",
  process: "curl",
  processPath: "/usr/bin/curl (me)",
  chain: ["HK", "PROXY"],
  rule: "final",
  start: "2026-01-02T03:04:05Z",
  source: "198.18.0.1:50000",
  address: "",
  network: "tcp",
  upload: 0,
  download: 2048,
  uploadTotal: 10,
  downloadTotal: 4096,
};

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
    settings: {
      tun: false,
      autoStart: false,
      traySpeed: false,
      systemProxy: false,
      bypass: ["localhost"],
      font: "",
      authorized: false,
    } as SettingsState,
    options: {
      directDns: "https://223.5.5.5/dns-query",
      proxyDns: null,
      realIp: ["+.lan"],
      sniff: true,
      tunStack: "mixed",
      tunMtu: 1500,
      tunStrictRoute: true,
      tunExclude: [],
    } as KernelOptions,
    update: { installed: "1.0.0", latest: "1.0.0", newer: false } as UpdateState,
    mode: "rule",
    /** The kernel's starts and stops. */
    calls: [] as string[],
    logs: [
      { time: "10:00:00", level: "INFO", message: "sing-box started" },
      { time: "10:00:01", level: "ERROR", message: "dial timeout" },
    ] as LogLine[],
    rules: [
      { key: "0", condition: "域名后缀 a.example", target: "DIRECT" },
      { key: "final", condition: "其他流量", target: "PROXY" },
    ] as Rule[],
    openAtLogin: false,
    denied: false,
    poll: (): unknown => ({ upload: 10, download: 4096, uploadRate: 0, downloadRate: 0, connections: [connection] }),
  };
  const find = (id: string) => state.subscriptions.find((s) => s.id === id)!;
  const native = {
    "Kernel.start": () => void state.calls.push(state.settings.tun ? "start tun" : "start"),
    "Kernel.stop": () => void state.calls.push("stop"),
    "Kernel.cleanUp": () => void state.calls.push("clean up"),
    "Kernel.poll": () => state.poll(),
    "Kernel.mode": () => state.mode,
    "Kernel.groups": () => state.groups,
    "Kernel.select": (group: string, now: string) => {
      state.groups = state.groups.map((g) => (g.name === group ? { ...g, now } : g));
    },
    "Kernel.test": (group: string | null) => {
      // The one at start finds the nodes silent, a later one finds the second.
      const delay = (i: number) => (group === null ? 0 : 100 * i);
      state.groups = state.groups.map((g) =>
        g.name === (group ?? "NODE") ? { ...g, members: g.members.map((m, i) => ({ ...m, delay: delay(i) })) } : g,
      );
    },
    "Kernel.logs": () => state.logs,
    "Kernel.close": (id: string | null) => void state.calls.push(`close ${id ?? "all"}`),
    "Rules.list": () => state.rules,
    "Rules.targets": () => ["DIRECT", "PROXY", "REJECT"],
    "Rules.add": (kind: string, value: string, target: string) => {
      if (value.includes(" ")) throw new Error("配置无效");
      state.rules = [{ key: "new", condition: `${kind} ${value}`, target }, ...state.rules];
    },
    "Settings.get": () => ({ ...state.settings }),
    "Settings.setTun": (on: boolean) => {
      state.settings.tun = on;
    },
    "Settings.setSystemProxy": (on: boolean) => {
      state.settings.systemProxy = on;
    },
    "Settings.setBypass": (hosts: string[]) => {
      state.settings.bypass = hosts;
    },
    "Settings.fonts": () => ["Menlo", "Songti SC"],
    "Settings.setFont": (family: string) => {
      state.settings.font = family;
    },
    "Settings.syncProxy": () => void state.calls.push(state.settings.systemProxy ? "proxy" : "no proxy"),
    "Settings.options": () => state.options,
    "Settings.setOptions": (options: KernelOptions) => {
      if (!options.directDns) throw new Error("DNS 地址格式错误");
      state.options = options;
    },
    "Updates.installed": () => state.update.installed,
    "Updates.check": () => state.update,
    "Updates.install": () => {
      state.update = { ...state.update, installed: state.update.latest, newer: false };
    },
    "Settings.setTraySpeed": (on: boolean) => {
      state.settings.traySpeed = on;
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
    "Subscriptions.edit": (id: string, name: string, url: string | null) => {
      if (!name) throw new Error("请填写订阅名称");
      Object.assign(find(id), { name }, url ? { host: new URL(url).host } : {});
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

/** Without those about the system's proxy, which follow each start and stop. */
const kernelCalls = (calls: string[]) => calls.filter((c) => !c.endsWith("proxy"));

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

test("starts a kernel that ended again, but not forever", async () => {
  const { state, options } = backend();
  let ends = 1;
  state.poll = () => {
    if (ends-- > 0) throw new Error("端口被占用");
    return null;
  };
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.waitUntil(() => kernelCalls(state.calls).length === 3);
  await app.waitFor("text:运行中");
  expect(kernelCalls(state.calls)).toEqual(["clean up", "start", "start"]);

  ends = 9;
  await app.waitFor("text:内核出错：端口被占用");
  expect(kernelCalls(state.calls)).toEqual(["clean up", "start", "start", "start"]);
});

test("searches and closes connections", async () => {
  const { state, options } = backend();
  state.poll = () => ({ upload: 0, download: 0, connections: [connection, { ...connection, id: "c2", host: "b.example:443" }] });
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-connections");
  await app.press("id:toggle");
  await app.waitFor("text:b.example:443");
  await app.type("id:search", "A.EX");
  await app.waitUntil(() => !app.texts().includes("b.example:443"));
  expect(app.texts()).toContain("a.example:443");
  await app.press("id:close-all");
  await app.waitUntil(() => state.calls.includes("close all"));
});

test("sorts connections, shows one and keeps those that ended", async () => {
  const { state, options } = backend();
  const slow = { ...connection, id: "c2", host: "b.example:443", download: 1 };
  let list = [connection, slow];
  state.poll = () => ({ upload: 0, download: 0, uploadRate: 0, downloadRate: 0, connections: list });
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-connections");
  await app.press("id:toggle");
  await app.waitFor("text:b.example:443");
  await app.press("text:a.example:443");
  await app.waitFor("text:PROXY → HK");
  expect(app.texts()).toContain("/usr/bin/curl (me)");
  await app.press("id:close-details");

  list = [slow];
  await app.waitFor("text:已关闭 1");
  await app.press("id:show-closed");
  await app.waitFor("text:a.example:443");
  expect(app.texts()).toContain("4.0 KB");
  expect(app.texts()).not.toContain("b.example:443");
});

test("the system proxy follows the setting and the kernel", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-settings");
  await app.press("id:system-proxy");
  await app.waitUntil(() => state.calls.includes("proxy"));
  await app.press("id:edit-bypass");
  await app.clear("id:bypass");
  await app.type("id:bypass", "a.example\n\n b.example ");
  await app.press("id:save-bypass");
  await app.waitUntil(() => state.settings.bypass.length === 2);
  expect(state.settings.bypass).toEqual(["a.example", "b.example"]);
  const before = state.calls.length;
  await app.press("id:toggle");
  await app.waitUntil(() => state.calls.length === before + 2);
  expect(state.calls.slice(before)).toEqual(["start", "proxy"]);
});

test("chooses a font and goes back to the system's", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-settings");
  await app.press("id:font");
  await app.waitUntil(() => app.menu() !== null);
  await app.chooseMenuItem("Songti SC");
  await app.waitFor("text:Songti SC ▾");
  expect(state.settings.font).toBe("Songti SC");
  await app.press("id:font");
  await app.waitUntil(() => app.menu() !== null);
  await app.chooseMenuItem("系统默认");
  await app.waitFor("text:系统默认 ▾");
  expect(state.settings.font).toBe("");
});

test("changes the kernel's options, and says when one is refused", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-settings");
  await app.press("id:edit-kernel");
  await app.waitFor("id:direct-dns");
  expect(app.texts()).not.toContain("代理 DNS");
  await app.clear("id:direct-dns");
  await app.press("id:save-kernel");
  await app.waitFor("text:DNS 地址格式错误");
  await app.type("id:direct-dns", "119.29.29.29");
  await app.press("id:sniff");
  await app.press("id:save-kernel");
  await app.waitUntil(() => state.options.directDns === "119.29.29.29");
  expect(state.options.sniff).toBe(false);
  expect(state.options.realIp).toEqual(["+.lan"]);
});

test("finds and installs a new kernel", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-settings");
  await app.press("id:check-update");
  await app.waitFor("text:已是最新版本");
  state.update = { installed: "1.0.0", latest: "1.0.1", newer: true };
  await app.press("id:check-update");
  await app.press("id:install-update");
  await app.waitFor("text:更新完成");
  expect(app.texts()).toContain("sing-box 1.0.1");
});

test("lists, searches and adds rules", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-rules");
  await app.waitFor("text:域名后缀 a.example");
  expect(app.texts()).toContain("直连 ▾");
  await app.press("id:kind-process_name");
  await app.type("id:rule-value", "bad name");
  await app.press("id:add-rule");
  await app.waitFor("text:配置无效");
  await app.clear("id:rule-value");
  await app.type("id:rule-value", "WeChat");
  await app.press("id:add-rule");
  await app.waitFor("text:process_name WeChat");
  expect(state.rules[0]!.target).toBe("DIRECT");
  await app.type("id:search", "其他");
  await app.waitFor("text:1 条，从上往下匹配");
});

test("shows and filters the log", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-logs");
  await app.waitFor("text:sing-box started");
  await app.press("id:log-problems");
  await app.waitUntil(() => !app.texts().includes("sing-box started"));
  expect(app.texts()).toContain("dial timeout");
  await app.press("id:log-pause");
  state.logs = [...state.logs, { time: "10:00:02", level: "ERROR", message: "later" }];
  await app.wait(1500);
  expect(app.texts()).not.toContain("later");
  await app.press("id:log-pause");
  await app.waitFor("text:later");
});

test("chooses a node and tests delays", async () => {
  const { state, options } = backend();
  state.mode = "global";
  const app = await open("./src/Preview.tsx", options);
  expect(app.texts()).toContain("启动内核后可以查看和切换节点");
  await app.press("id:toggle");
  await app.waitFor("text:超时");
  // Leaving the rules out shows next to the state.
  expect(app.texts()).toContain("运行中 · 全局");
  state.mode = "rule";
  await app.waitFor("text:运行中");
  await app.press("id:member-A / JP");
  expect(state.groups[1]!.now).toBe("A / JP");
  await app.press("id:test-NODE");
  await app.waitFor("text:100 ms");
  expect(app.texts().filter((t) => t === "超时").length).toBe(1);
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

  await app.press("id:edit-A");
  await app.clear("id:edit-name");
  await app.press("id:save-edit");
  await app.waitFor("text:请填写订阅名称");
  await app.type("id:edit-name", "机场");
  await app.type("id:edit-url", "https://c.example/token");
  await app.press("id:save-edit");
  await app.waitFor("text:c.example");
  expect(app.texts()).toContain("机场");
  expect(app.texts()).not.toContain("保存");

  await app.press("id:enable-机场");
  await app.waitFor("text:b.example");
  expect(state.subscriptions[0]!.enabled).toBe(false);
  await app.press("id:remove-机场");
  await app.press("id:confirm-机场");
  await app.waitUntil(() => !app.texts().includes("c.example"));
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
  expect(kernelCalls(state.calls)).toEqual(["clean up", "start"]);

  state.denied = false;
  await app.press("id:tun");
  await app.waitFor("text:已授权");
  await app.waitUntil(() => kernelCalls(state.calls).length === 4);
  expect(kernelCalls(state.calls)).toEqual(["clean up", "start", "stop", "start tun"]);
});

test("starts the kernel with the app when set so", async () => {
  const { state, options } = backend();
  state.settings.autoStart = true;
  const app = await open("./src/Preview.tsx", options);
  await app.waitFor("text:运行中");
  expect(kernelCalls(state.calls)).toEqual(["clean up", "start"]);
});

test("opens at login when set so", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-settings");
  await app.press("id:open-at-login");
  await app.waitUntil(() => state.openAtLogin);
});
