// The UI over stand-ins for the Rust side, which has tests of its own.
import { drawn, wave } from "./src/ui/wave";
import type { Group, Member, Switch } from "app-native";
import { expect, open as openApp, test } from "nsh/test";
import { type Native, backend, connection, node } from "./stand-in";
import { siteOf } from "./src/domains";
import { newDraft } from "./src/drafts";
import { isEnough } from "./src/global-keys";
import { arrange, orderOf } from "./src/groups";
import { partsOf, patternOf } from "./src/policies";
import { matches } from "./src/search";
import { t } from "./src/i18n";
import { PLACES } from "./src/setting-places";
import theme from "./theme.json";

/** In Chinese, but for the tests of the other language. */
const open: typeof openApp = (entry, options) => openApp(entry, { locale: "zh-CN", ...options });

/** What the app puts in the menu bar. */
interface Menu {
  label: string;
  submenu?: Menu[];
  disabled?: boolean;
}

/** Without those about the system's proxy, which follow each start and stop. */
const kernelCalls = (calls: string[]) => calls.filter((c) => !c.endsWith("proxy") && c !== "sets due");

test("starts, shows connections, stops", async () => {
  const app = await open("./src/Preview.tsx", backend().options);
  await app.press("id:page-connections");
  await app.press("id:toggle");
  await app.waitFor("text:a.example:443");
  expect(app.texts()).toContain("运行中");
  expect(app.texts()).toContain("2.0 KB/s");
  expect(app.texts()).toContain("1 个连接");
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
  await app.waitFor("text:内核出错");
  expect(app.texts()).toContain("端口被占用");
  expect(kernelCalls(state.calls)).toEqual(["clean up", "start", "start", "start"]);
});

test("searches and closes connections", async () => {
  const { state, options } = backend();
  state.poll = () => ({
    upload: 0,
    download: 0,
    uploadRate: 0,
    downloadRate: 0,
    connections: [connection, { ...connection, id: "c2", host: "b.example:443" }],
  });
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-connections");
  await app.press("id:toggle");
  await app.waitFor("text:b.example:443");
  // Titles sort by their column: up, down, and back.
  const rows = () => app.texts().filter((t) => /^[ab]\.example:443$/.test(t));
  await app.press("role:button[按目标排序]");
  await app.press("role:button[按目标排序，升序]");
  await app.waitUntil(() => rows()[0] === "b.example:443");
  await app.press("role:button[按目标排序，降序]");
  await app.waitUntil(() => rows()[0] === "a.example:443");
  await app.type("id:search", "A.EX");
  await app.waitUntil(() => !app.texts().includes("b.example:443"));
  expect(app.texts()).toContain("a.example:443");
  // Only what was searched for is closed.
  app.onDialog(() => "断开");
  await app.press("id:connections-more");
  await app.press("role:menuitem[断开搜索到的 1 个连接…]");
  await app.waitUntil(() => state.calls.includes("close c1"));
  expect(state.calls).not.toContain("close c2");
  await app.clear("id:search");
  app.onDialog(() => "取消");
  await app.press("id:connections-more");
  await app.press("role:menuitem[断开全部连接…]");
  await app.clock!.runFor(100);
  expect(state.calls).not.toContain("close all");
  app.onDialog(() => "全部断开");
  await app.press("id:connections-more");
  await app.press("role:menuitem[断开全部连接…]");
  await app.waitUntil(() => state.calls.includes("close all"));
});

test("shows the port at the program's end where there is room, and finds a connection by it", async () => {
  const { state, options } = backend();
  const other = { ...connection, id: "c2", host: "b.example:443", source: "127.0.0.1:9000" };
  state.poll = () => ({ upload: 0, download: 0, uploadRate: 0, downloadRate: 0, connections: [connection, other] });
  const narrow = await open("./src/Preview.tsx", { ...options, width: 1080 });
  await narrow.press("id:page-connections");
  await narrow.press("id:toggle");
  await narrow.waitFor("text:b.example:443");
  expect(narrow.layout("id:sort-port")).toBeNull();

  const app = await open("./src/Preview.tsx", { ...options, width: 1300 });
  await app.press("id:page-connections");
  await app.press("id:toggle");
  await app.waitFor("text:50000");
  // By its number, and not by its first digit.
  await app.press("id:sort-port");
  const ports = () => app.texts().filter((t) => t === "50000" || t === "9000");
  await app.waitUntil(() => ports()[0] === "9000");
  await app.type("id:search", "9000");
  await app.waitUntil(() => !app.texts().includes("a.example:443"));
  expect(app.texts()).toContain("b.example:443");
  // A part of a port is in too many of them.
  await app.clear("id:search");
  await app.type("id:search", "900");
  await app.waitUntil(() => !app.texts().includes("b.example:443"));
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
  await app.waitFor("id:connection-rule");
  expect(app.texts()).toContain("PROXY");
  expect(app.texts()).toContain("/usr/bin/curl (me)");
  expect(app.texts()).toContain("这个网站改走");
  await app.press("id:end-connection");
  expect(state.calls).toContain("close c1");
  await app.clock!.runFor(300);

  list = [slow];
  state.closed = [{ ...connection, download: 0, end: Date.parse(connection.start) + 7000 }];
  await app.press("id:show-closed");
  await app.waitFor("text:a.example:443");
  expect(app.texts()).toContain("4.0 KB");
  expect(app.texts()).toContain("7 秒");
  expect(app.texts()).not.toContain("b.example:443");
  await app.press("id:connections-more");
  await app.press("role:menuitem[清空已关闭的连接]");
  await app.waitUntil(() => !app.texts().includes("a.example:443"));
  expect(state.closed).toEqual([]);
  await app.press("id:show-open");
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

test("does not take a system proxy that could not be set for one", async () => {
  const { state, options } = backend();
  let isRefused = true;
  const told: string[] = [];
  const native: Native = {
    ...options.modules["app-native"],
    "Settings.syncProxy": () => {
      if (isRefused && state.settings.systemProxy) throw new Error("设置系统代理失败：requires admin privileges");
    },
  };
  const nsh = { "Notifications.show": (n: { title: string }) => void told.push(n.title) };
  const modules = { ...options.modules, "app-native": native, nsh };
  const app = await open("./src/Preview.tsx", { ...options, modules });
  await app.press("id:toggle");
  await app.press("id:side-system-proxy");
  await app.waitFor("text:设置系统代理失败：requires admin privileges");
  expect(app.texts()).toContain("没有接管流量，仅代理端口可用");
  // Trying again is no success yet: the step of a new user stays, and so does the reason.
  await app.press("id:page-nodes");
  await app.press("id:retry-proxy");
  await app.clock!.runFor(1000);
  await app.waitFor("id:step-system-proxy");
  // Another switch that fails has its own words and its own button.
  state.denied = true;
  await app.press("id:page-overview");
  await app.press("id:side-tun");
  await app.waitFor("text:已取消授权");
  expect(app.texts()).toContain("设置系统代理失败：requires admin privileges");
  await app.press("id:dismiss-problem");
  await app.waitUntil(() => !app.texts().includes("已取消授权"));
  // The settings tell it beside the switch, and elsewhere it is above the page.
  await app.press("id:page-settings");
  await app.waitFor("id:settings-general");
  expect(app.layout("id:retry-proxy")).toBeNull();
  await app.press("id:settings-general");
  isRefused = false;
  await app.press("id:retry-proxy");
  await app.waitUntil(() => app.layout("id:retry-proxy") === null);
  expect(app.texts()).not.toContain("没有接管流量，仅代理端口可用");
  expect(told).toEqual([]);
});

test("says when something else changed the system proxy", async () => {
  const { state, options } = backend();
  state.settings.systemProxy = true;
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.clock!.runFor(1000);
  expect(app.layout("id:take-proxy-back")).toBeNull();
  state.proxyTaken = true;
  await app.clock!.runFor(10_000);
  await app.waitFor("id:take-proxy-back");
  expect(app.texts()).toContain("没有接管流量，仅代理端口可用");
  state.proxyTaken = false;
  await app.press("id:take-proxy-back");
  await app.waitUntil(() => app.layout("id:take-proxy-back") === null);
});

test("offers a public DNS server when the system asks the router", async () => {
  const { state, options } = backend();
  state.asksRouter = true;
  Object.assign(state.settings, { tun: true, authorized: true });
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.clock!.runFor(10_000);
  await app.press("id:use-public-dns");
  await app.waitUntil(() => state.settings.publicDns && app.layout("id:use-public-dns") === null);
  await app.press("id:page-settings");
  await app.press("id:public-dns");
  await app.waitUntil(() => !state.settings.publicDns);
  await app.press("id:block-ipv6");
  await app.waitUntil(() => !state.settings.blockIpv6);
  // Who wants it so is not asked again.
  await app.press("id:page-nodes");
  await app.clock!.runFor(10_000);
  await app.press("id:keep-router-dns");
  await app.clock!.runFor(20_000);
  expect(app.layout("id:keep-router-dns")).toBeNull();
});

test("knows the site a host is a part of", () => {
  expect(siteOf("cdn.a.example.com")).toBe("example.com");
  expect(siteOf("www.example.com.cn")).toBe("example.com.cn");
  expect(["example.com", "example.com.cn", "localhost"].map(siteOf)).toEqual(["", "", ""]);
});

test("puts a setting to use that was changed while the kernel started", async () => {
  const { state, options } = backend();
  state.settings.authorized = true;
  let goOn = () => {};
  const native: Native = {
    ...options.modules["app-native"],
    "Kernel.start": async () => {
      state.calls.push(state.settings.tun ? "start tun" : "start");
      if (!state.settings.tun) await new Promise<void>((done) => (goOn = done));
    },
  };
  const app = await open("./src/Preview.tsx", { ...options, modules: { ...options.modules, "app-native": native } });
  await app.press("id:toggle");
  await app.waitFor("text:正在启动");
  await app.press("id:side-tun");
  await app.waitUntil(() => state.settings.tun);
  goOn();
  await app.waitUntil(() => state.calls.includes("start tun"));
  await app.waitFor("text:运行中");
  expect(kernelCalls(state.calls)).toEqual(["clean up", "start", "stop", "start tun"]);
});

test("shows the memory of the kernel and the app, and starts the kernel anew", async () => {
  const { state, options } = backend();
  const told: string[] = [];
  const nsh = { "Notifications.show": (n: { title: string }) => void told.push(n.title) };
  let goOn: (() => void) | undefined;
  const native: Native = {
    ...options.modules["app-native"],
    "Kernel.stop": async () => {
      state.calls.push("stop");
      await new Promise<void>((done) => (goOn = done));
    },
  };
  const app = await open("./src/Preview.tsx", {
    ...options,
    modules: { ...options.modules, "app-native": native, nsh },
  });
  await app.waitFor("text:内存 82.0 MB");
  expect(app.texts().some((text) => /^云帆 v\d/.test(text))).toBe(true);
  expect(app.texts()).toContain("直挂云帆济沧海。");
  await expect(app.press("id:restart-kernel")).rejects.toMatchObject({ code: "ERR_NSH_TEST_DISABLED" });
  // The switches stay under the pointer as the kernel comes and goes.
  const places = () => ["toggle", "side-tun", "mode-rule"].map((id) => app.layout(`id:${id}`)?.y);
  const before = places();
  await app.press("id:toggle");
  await app.waitFor("text:内存 41.0 MB");
  await app.waitFor("text:HK");
  expect(places()).toEqual(before);
  await app.press("id:restart-kernel");
  await app.waitFor("text:正在重启");
  // Nothing asks a user to start what starts by itself.
  expect(app.layout("id:start")).toBeNull();
  await expect(app.press("id:toggle")).rejects.toMatchObject({ code: "ERR_NSH_TEST_DISABLED" });
  // What changes meanwhile is put to use after that.
  await app.press("id:side-tun");
  await app.waitUntil(() => state.settings.tun);
  goOn?.();
  await app.waitUntil(() => state.calls.filter((c) => c === "stop").length === 2);
  goOn?.();
  await app.waitFor("text:运行中");
  expect(kernelCalls(state.calls).at(-1)).toBe("start tun");
  expect(told).toEqual([]);
  // Of one that runs as root the system tells only the most it can be.
  state.settings.tun = true;
  await app.clock!.runFor(3000);
  await app.waitFor("text:内存 ≤ 41.0 MB");
});

test("goes on after the app was restarted as it was before", async () => {
  const { state, options } = backend();
  let restarts = 0;
  const desktop = { ...options.modules["nsh/desktop"], "Application.restart": () => void restarts++ };
  const modules = { ...options.modules, "nsh/desktop": desktop };
  const app = await open("./App.tsx", { ...options, modules });
  await app.reopen();
  await app.press("id:toggle");
  await app.waitFor("text:运行中");
  await app.press("id:restart-app");
  await app.waitUntil(() => restarts === 1);

  // The kernel starts though the setting does not say so, and the window is back.
  state.calls.length = 0;
  const next = await open("./App.tsx", { ...options, modules, storage: app.storage() });
  await next.waitFor("text:运行中");
  expect(kernelCalls(state.calls)).toEqual(["clean up", "start"]);
  // The start after that is one like any other.
  state.calls.length = 0;
  const last = await open("./App.tsx", { ...options, modules, storage: next.storage() });
  await last.clock!.runFor(5000);
  expect(kernelCalls(state.calls)).toEqual(["clean up"]);
  expect(last.texts()).toEqual([]);
});

test("holds the whole sidebar in the smallest window, and in the lowest that names all of it", async () => {
  for (const [width, height, last] of [
    [760, 440, "text:HK"],
    [1080, 590, "id:side-speed"],
  ] as const) {
    const { state, options } = backend();
    state.settings.systemProxy = true;
    const app = await open("./src/Preview.tsx", { ...options, width, height });
    await app.press("id:page-logs");
    await app.press("id:toggle");
    await app.waitFor("text:HK");
    const box = app.layout(last)!;
    expect(box.y + box.height).toBeLessThanOrEqual(height);
    expect(app.layout("id:side-speed") === null).toBe(width === 760);
  }
});

test("folds the sidebar, and keeps it so", async () => {
  const { options } = backend();
  const app = await open("./src/Preview.tsx", { ...options, width: 1100, height: 700 });
  const isWhole = () => app.layout("id:side-speed") !== null;
  await app.waitFor("id:side-speed");
  await app.press("id:fold-sidebar");
  await app.waitUntil(() => !isWhole());
  // It is still there to unfold it.
  await app.press("label:展开侧栏");
  await app.waitUntil(isWhole);
  // Too small a window decides by itself.
  const small = await open("./src/Preview.tsx", { ...options, width: 760, height: 440 });
  await small.waitFor("id:page-overview");
  expect(small.layout("id:fold-sidebar")).toBeNull();
});

test("finds a font by typing", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-settings");
  await app.press("id:settings-general");
  await app.type("id:font-search", "song");
  await app.waitFor("text:Songti SC");
  expect(app.texts()).not.toContain("Menlo");
  await app.press("text:Songti SC");
  await app.waitUntil(() => state.settings.font === "Songti SC");
});

test("stays light or dark, or follows the system", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-settings");
  await app.press("id:settings-general");
  for (const appearance of ["dark", "light", "system"]) {
    await app.press(`id:appearance-${appearance}`);
    await app.waitUntil(() => state.settings.appearance === appearance);
  }
});

test("finds a setting by what people call it, and goes to its place", async () => {
  const { options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-settings");
  await app.type("id:search", "mtu");
  await app.waitFor("text:内核和节点 · 高级");
  expect(app.shows("id:tun")).toBe(false);
  await app.press("id:found-settingsForms.kernel");
  await app.waitFor("id:edit-kernel");
  await app.type("id:search", "nothing like it");
  await app.waitFor("text:没有符合「nothing like it」的设置");
  await app.press("id:clear-search");
  await app.waitFor("id:edit-kernel");
  // Each place is one that is there.
  for (const place of PLACES) {
    await app.type("id:search", t(place.name, { locale: "zh" }));
    await app.press(`id:found-${place.name}`);
    expect(app.texts()).toContain(t(place.group, { locale: "zh" }));
  }
});

test("finds each setting of the Tailscale network by its own name", async () => {
  const { state, options } = backend();
  Object.assign(state.settings, { tailscale: true });
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-settings");
  for (const name of ["子网路由", "允许连入的端口", "共享网段", "用作出口节点"]) {
    await app.type("id:search", name);
    expect(app.texts().some((s) => s.startsWith("没有符合"))).toBe(false);
    await app.clear("id:search");
  }
});

test("keeps what the user goes on to type while a form is saved", async () => {
  const names: { old: string; name: string }[] = [];
  const form = newDraft<{ old: string; name: string }>((d) => d.name);
  let done: (worked: boolean) => void = () => {};
  const save = () =>
    form.save(
      (sent) => {
        names.push(sent);
        return new Promise((resolve) => (done = resolve));
      },
      (sent) => ({ old: sent.name }),
    );
  // It closes with what was saved, and stays with what was not.
  await form.open({ old: "a", name: "b" });
  let saving = save();
  done(false);
  expect([await saving, form.now()]).toEqual([false, { old: "a", name: "b" }]);
  saving = save();
  done(true);
  expect([await saving, form.now()]).toEqual([true, null]);
  // What came later is a change of what there is by then.
  await form.open({ old: "a", name: "b" });
  saving = save();
  form.change({ name: "c" });
  done(true);
  expect([await saving, form.now()]).toEqual([true, { old: "b", name: "c" }]);
  form.close();
  // Another form is none of its business, not even one that looks the same.
  await form.open({ old: "a", name: "b" });
  saving = save();
  form.close();
  await form.open({ old: "a", name: "b" });
  done(true);
  expect([await saving, form.now()]).toEqual([true, { old: "a", name: "b" }]);
  form.close();
  expect(names.length).toBe(4);
});

test("lets the user go on with the next one while a rule set downloads", async () => {
  const { state, options } = backend();
  let arrive = () => {};
  const add = options.modules["app-native"]["RuleSets.add"];
  const native: Native = {
    ...options.modules["app-native"],
    "RuleSets.add": async (name: string, url: string) => {
      await new Promise<void>((resolve) => (arrive = resolve));
      return add(name, url);
    },
  };
  const app = await open("./src/Preview.tsx", { ...options, modules: { ...options.modules, "app-native": native } });
  await app.press("id:page-rules");
  await app.press("id:show-rule-sets");
  await app.press("id:open-add-set");
  await app.type("id:set-name", "first");
  await app.press("id:add-set");
  await app.clear("id:set-name");
  await app.type("id:set-name", "second");
  arrive();
  await app.waitFor("text:first");
  expect(app.value("id:set-name")).toBe("second");
  await app.waitUntil(() => state.ruleSets.some((s) => s.name === "first"));
});

test("says on any page why a setting failed, and once where it stands", async () => {
  const { state, options } = backend();
  Object.assign(state.settings, { tun: true, authorized: true });
  state.asksRouter = true;
  let [isRefused, isStuck] = [true, true];
  const setPublicDns = options.modules["app-native"]["Settings.setPublicDns"];
  const native: Native = {
    ...options.modules["app-native"],
    "Settings.setPublicDns": (on: boolean) => {
      if (isRefused) throw new Error("磁盘已满");
      return setPublicDns(on);
    },
    "Settings.syncDns": () => {
      if (isStuck && state.settings.publicDns) throw new Error("没有权限修改网络设置");
    },
  };
  const app = await open("./src/Preview.tsx", { ...options, modules: { ...options.modules, "app-native": native } });
  await app.press("id:toggle");
  await app.press("id:page-nodes");
  await app.clock!.runFor(10_000);
  await app.press("id:use-public-dns");
  await app.waitFor("text:磁盘已满");
  await app.press("id:dismiss-problem");
  await app.waitUntil(() => !app.texts().includes("磁盘已满"));
  // The setting is kept, but macOS does not follow.
  isRefused = false;
  await app.press("id:use-public-dns");
  await app.waitFor("text:没有权限修改网络设置");
  isStuck = false;
  await app.press("id:retry-dns");
  await app.waitUntil(() => app.layout("id:retry-dns") === null);
  // Beside the setting it need not stand above the page too, nor follow the user from there.
  isRefused = true;
  await app.press("id:page-settings");
  await app.press("id:public-dns");
  await app.waitFor("text:磁盘已满");
  expect(app.layout("id:dismiss-problem")).toBeNull();
  await app.press("id:page-nodes");
  expect(app.texts()).not.toContain("磁盘已满");
  await app.press("id:page-settings");
  await app.waitFor("text:磁盘已满");
});

test("says why a setting failed also when its place is not in sight", async () => {
  const { state, options } = backend();
  Object.assign(state.settings, { authorized: true, share: "proxy" });
  let fail = () => {};
  const late = () => new Promise<void>((_, reject) => (fail = () => reject(new Error("磁盘已满"))));
  const native: Native = {
    ...options.modules["app-native"],
    "Settings.setPublicDns": late,
    "Settings.setBypass": late,
  };
  const app = await open("./src/Preview.tsx", { ...options, modules: { ...options.modules, "app-native": native } });
  const isAbove = () => app.layout("id:dismiss-problem") !== null;
  const choose = async (label: string) => {
    await app.press("id:share");
    await app.press(`role:option[${label}]`);
    await app.clock!.runFor(300);
  };
  await app.press("id:page-settings");
  // The search is in the place of the settings.
  await app.press("id:public-dns");
  await app.type("id:search", "字体");
  fail();
  await app.waitFor("text:磁盘已满");
  expect(isAbove()).toBe(true);
  await app.clear("id:search");
  await app.waitUntil(() => !isAbove());
  expect(app.texts()).toContain("磁盘已满");
  // A form that is folded up has no room for it.
  await app.press("id:edit-bypass");
  await app.type("id:bypass", "a.example");
  await app.press("id:save-bypass");
  await app.press("id:edit-bypass");
  fail();
  await app.waitUntil(isAbove);
  await app.press("id:dismiss-problem");
  // Nor has one whose setting is off.
  await app.press("id:settings-sharing");
  await app.press("id:edit-login");
  await app.type("id:login-user", "me");
  await choose("关闭");
  await app.waitUntil(() => state.settings.share === "off");
  await choose("作为网关（实验）");
  await app.waitFor("text:作为网关需要先开启 TUN 模式");
  expect(isAbove()).toBe(true);
});

test("does not say again on another tab of the rules why a setting of the sets failed", async () => {
  const { state, options } = backend();
  state.denied = true;
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-rules");
  await app.press("id:show-rule-sets");
  await app.press("id:sets-interval");
  await app.press("role:option[每周更新]");
  await app.waitFor("text:磁盘已满");
  expect(app.layout("id:dismiss-problem")).toBeNull();
  await app.press("id:show-rules");
  await app.waitFor("id:more-cn");
  expect(app.texts()).not.toContain("磁盘已满");
});

test("goes on with a rule and with nodes that were typed on while they were saved", async () => {
  const { state, options } = backend();
  const real = options.modules["app-native"];
  let arrive = () => {};
  const wait = () => new Promise<void>((resolve) => (arrive = resolve));
  const sent: string[] = [];
  const native: Native = {
    ...real,
    "Rules.edit": async (...of) => {
      await wait();
      return real["Rules.edit"](...of);
    },
    "Subscriptions.addNodes": async (id, links) => {
      await wait();
      sent.push(links);
      return real["Subscriptions.addNodes"](id, links);
    },
  };
  state.subscriptions.push({ ...state.subscriptions[0]!, id: "3", name: "own", host: "", manual: true, nodes: [] });
  const app = await open("./src/Preview.tsx", { ...options, modules: { ...options.modules, "app-native": native } });
  await app.press("id:page-rules");
  await app.press("id:more-cn");
  await app.press("role:menuitem[修改备注…]");
  await app.type("id:edit-note", "one");
  await app.press("id:save-edit");
  await app.type("id:edit-note", " two");
  arrive();
  await app.waitUntil(() => state.rules.some((r) => r.note === "one"));
  await app.clock!.runFor(300);
  expect(app.value("id:edit-note")).toBe("one two");
  // By now the rule is another one than the editor was opened for.
  await app.press("id:save-edit");
  arrive();
  await app.waitUntil(() => app.layout("id:edit-note") === null);
  expect(state.rules.filter((r) => r.note === "one two").length).toBe(1);

  await app.press("id:page-subscriptions");
  await app.press("id:subscription-more-own");
  await app.press("role:menuitem[编辑…]");
  await app.type("id:node-links", "trojan://p@a.example:443#a");
  await app.press("id:save-edit");
  await app.type("id:node-links", "\ntrojan://p@b.example:443#b");
  await app.clock!.runFor(100);
  arrive();
  await app.waitUntil(() => app.value("id:node-links") === "trojan://p@b.example:443#b");
  await app.press("id:save-edit");
  await app.clock!.runFor(100);
  arrive();
  await app.waitUntil(() => app.layout("id:node-links") === null);
  expect(sent).toEqual(["trojan://p@a.example:443#a", "trojan://p@b.example:443#b"]);
});

test("keeps an exported backup behind a password", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-settings");
  await app.press("id:settings-tools");
  await app.press("id:export");
  await app.type("id:backup-password", "secret");
  // One that was mistyped could never be opened again.
  await app.type("id:backup-password-again", "secrex");
  await app.waitFor("text:两次输入的密码不一样");
  await app.clear("id:backup-password-again");
  await app.type("id:backup-password-again", "secret");
  await app.press("id:save-backup");
  await app.waitFor("text:已导出并加密，恢复时要输入密码。");
  expect(state.calls).toContain("export /tmp/backup.json with secret");
  // It is asked for again, and a wrong one leaves room for another try.
  state.lockedBy = "secret";
  await app.press("id:import");
  await app.type("id:backup-password", "secre");
  await app.press("id:unlock-backup");
  await app.waitFor("text:密码不对，或文件已损坏");
  expect(state.calls.some((c) => c.startsWith("import"))).toBe(false);
  await app.type("id:backup-password", "t");
  await app.press("id:unlock-backup");
  await app.waitFor("text:已恢复。之前的内容也留了备份。");
  expect(state.calls).toContain("import /tmp/other.json");
});

test("fills in what a QR code holds, and adds nothing by itself", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-subscriptions");
  await app.press("id:open-add-subscription");
  const picture = new URL("./icon.svg", import.meta.url).href;
  await app.paste("id:add-name", { files: [picture] });
  await app.waitFor("text:图片里没有找到二维码");
  state.inPicture = { url: "https://s.example/sub", name: "主力", links: "" };
  await app.paste("id:add-url", { files: [picture] });
  await app.waitFor("text:已从二维码读出，确认后点“添加”。");
  expect(state.subscriptions.length).toBe(1);
  await app.press("id:add");
  await app.waitUntil(() => state.subscriptions.at(-1)!.name === "主力");
  // Nodes go to the other form, one picture after the other.
  await app.press("id:open-add-subscription");
  state.inPicture = { url: null, name: "", links: "trojan://p@a.example:443#a" };
  await app.dropFiles("id:add-url", ["file:///tmp/a%20b.png"]);
  await app.waitFor("id:node-links");
  expect(state.calls).toContain("read /tmp/a b.png");
  state.inPicture = { url: null, name: "", links: "trojan://p@b.example:443#b" };
  await app.press("id:from-code");
  await app.press("role:menuitem[选择图片…]");
  await app.waitUntil(() => state.calls.includes("read /tmp/other.json"));
  await app.press("id:add");
  await app.waitUntil(() => state.subscriptions.at(-1)!.nodes.length === 2);
});

test("forwards a port to one address", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-settings");
  await app.press("id:settings-sharing");
  await app.press("id:add-port");
  await app.press("id:add-port-rule");
  await app.press("id:port-target");
  await app.type("id:port-target-search", "JP");
  await app.keyboard.press("enter");
  await app.press("id:port-more-options");
  await app.type("id:port-user", "me");
  await app.type("id:port-to", "db.example.com:5432");
  // What only a proxy has goes out of sight, and is not kept.
  expect(app.layout("id:port-user")).toBeNull();
  expect(app.layout("id:add-port-rule")).toBeNull();
  await app.press("id:save-port-way");
  await app.waitUntil(() => state.ports.length === 1);
  const { to, user, rules } = state.ports[0]!;
  expect([to, user, rules]).toEqual(["db.example.com:5432", "", []]);
  await app.waitFor("text:/转发到 db.example.com:5432/");
});

test("keeps backups on a server", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-settings");
  await app.press("id:settings-tools");
  await app.press("id:webdav-edit");
  await app.type("id:webdav-url", "https://dav.example.com/a");
  await app.type("id:webdav-user", "wrong");
  await app.press("id:webdav-save");
  await app.waitFor("text:请设置备份密码");
  await app.type("id:webdav-lock", "secret");
  await app.press("id:webdav-save");
  // The first goes at once, so the user sees what is wrong.
  await app.waitFor("text:用户名或密码不对");
  await app.press("id:webdav-edit");
  await app.clear("id:webdav-user");
  await app.type("id:webdav-user", "u");
  await app.press("id:webdav-save");
  await app.waitFor("text:已备份。");
  expect(state.webdav.hours).toBe(24);
  await app.press("id:webdav-look");
  await app.waitFor("text:其他 Mac");
  app.onDialog(() => "恢复");
  await app.press("id:take-b");
  await app.waitUntil(() => state.calls.includes("restore b"));
});

test("asks before it drops what was typed for the backups on a server", async () => {
  const { options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-settings");
  await app.press("id:settings-tools");
  await app.press("id:webdav-edit");
  await app.type("id:webdav-url", "https://dav.example.com/a");
  let answer = "取消";
  let asked = 0;
  app.onDialog(() => (asked++, answer));
  await app.keyboard.press("escape");
  await app.waitUntil(() => asked === 1);
  expect(app.value("id:webdav-url")).toBe("https://dav.example.com/a");
  answer = "放弃修改";
  await app.keyboard.press("escape");
  await app.waitUntil(() => app.layout("id:webdav-url") === null);
  // One with nothing in it closes at once.
  await app.press("id:webdav-edit");
  await app.keyboard.press("escape");
  await app.waitUntil(() => app.layout("id:webdav-url") === null);
  expect(asked).toBe(2);
});

test("listens for the user's keys in any app", async () => {
  const { options } = backend();
  const heard = new Set<string>();
  const desktop = {
    "GlobalShortcut.register": (keys: string) => {
      if (keys === "ctrl+alt+t") return false;
      heard.add(keys);
      return true;
    },
    "GlobalShortcut.unregisterAll": () => heard.clear(),
  };
  const storage = { "global-keys": JSON.stringify({ "system-proxy": "ctrl+alt+s", tun: "ctrl+alt+t" }) };
  const app = await open("./App.tsx", {
    ...options,
    modules: { ...options.modules, "nsh/desktop": desktop },
    storage,
  });
  await app.openWithUrl("clash://install-config");
  await app.waitUntil(() => heard.has("ctrl+alt+s"));
  await app.press("id:page-settings");
  await app.press("id:settings-general");
  await app.waitFor("text:开关 TUN 模式的快捷键被其他软件占用，没有生效，请换一组。");
  // Nothing acts while new ones are pressed. Those cannot be here, where there is no keyboard to record from.
  await app.press("id:keys-kernel");
  await app.waitUntil(() => heard.size === 0);
  await app.press("id:page-logs");
  await app.waitUntil(() => heard.has("ctrl+alt+s"));
  // Those that all apps have would stop to work in them.
  expect(["ctrl+alt+k", "cmd+shift+p", "f9", "shift+f9"].every(isEnough)).toBe(true);
  expect(["cmd+c", "k", "shift+a", "alt+space"].some(isEnough)).toBe(false);
});

test("lets one rule rest", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-rules");
  await app.press("id:more-cn");
  await app.press("role:menuitem[停用]");
  await app.waitFor("text:已停用");
  expect(state.rules.find((r) => r.value === "cn")!.on).toBe(false);
  await app.press("id:more-cn");
  await app.press("role:menuitem[启用]");
  await app.waitUntil(() => !app.texts().includes("已停用"));
});

test("fills in what a page asks for, and adds nothing by itself", async () => {
  const { state, options } = backend();
  const app = await open("./App.tsx", options);
  await app.openWithUrl("clash://install-config?url=https%3A%2F%2Fs.example%2Fsub&name=A");
  await app.waitFor("text:有网页要添加这个订阅。确认来源可信，再点“添加”。");
  expect(app.value("id:add-url")).toBe("https://s.example/sub");
  expect(state.subscriptions.length).toBe(1);
  // What is not a subscription leaves the form as it is, and another one asks first.
  await app.openWithUrl("sing-box://import-remote-profile");
  await app.waitFor("text:网页打开的链接里没有订阅网址");
  expect(app.value("id:add-url")).toBe("https://s.example/sub");
  let answer = "取消";
  let asked = 0;
  app.onDialog(() => (asked++, answer));
  const other = "clash://install-config?url=https%3A%2F%2Ft.example%2Fsub&name=B";
  await app.openWithUrl(other);
  await app.waitUntil(() => asked === 1);
  expect(app.value("id:add-url")).toBe("https://s.example/sub");
  answer = "替换";
  await app.openWithUrl(other);
  await app.waitUntil(() => app.value("id:add-url") === "https://t.example/sub");
  expect(asked).toBe(2);
});

test("shows the QR code of a node and of a subscription", async () => {
  const { state, options } = backend();
  state.subscriptions[0]!.nodes.push(node("JP", "vless"));
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-subscriptions");
  await app.press("id:subscription-more-A");
  await app.press("role:menuitem[二维码…]");
  await app.press("id:copy-link");
  await app.waitFor("text:已复制");
  expect(app.clipboard()).toBe("https://a.example/sub");
  await app.press("id:close-code");
  await app.press("id:toggle");
  await app.waitFor("text:HK");
  await app.press("id:page-nodes");
  await app.waitFor("id:member-A / HK");
  await app.rightClick("id:member-A / HK");
  await app.chooseMenuItem("二维码…");
  await app.waitFor("id:copy-link");
});

test("goes back to a backup, exports and imports", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-settings");
  await app.press("id:settings-tools");
  let answer = "取消";
  app.onDialog(() => answer);
  const restore = async () => {
    await app.press("id:restore");
    await app.press("role:menuitem[2026-01-02 03:04  2 条规则，1 个订阅]");
    await app.clock!.runFor(300);
  };
  await restore();
  expect(state.calls.some((c) => c.startsWith("restore"))).toBe(false);
  answer = "恢复";
  await restore();
  await app.waitFor("text:已恢复到 2026-01-02 03:04。恢复前的内容也留了备份。");
  expect(state.calls).toContain(`restore ${state.backups[0]!.time}`);
  await app.press("id:export");
  await app.press("id:save-backup");
  await app.waitFor("text:已导出。文件里有订阅链接和密码，不要发给别人。");
  expect(state.calls).toContain("export /tmp/backup.json");
  answer = "替换";
  await app.press("id:import");
  await app.waitFor("text:这不是云帆的备份文件");
});

test("tells of a node that does not answer, and leaves it", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.waitFor("text:运行中");
  state.failing = null;
  await app.clock!.runFor(5 * 60_000);
  expect(app.texts().some((t) => t.includes("没有响应"))).toBe(false);
  // Without the rules it still goes through the node.
  state.mode = "global";
  state.failing = ["A / HK"];
  await app.clock!.runFor(100_000);
  await app.waitFor("text:节点「A / HK」没有响应。");
  expect(state.calls.filter((c) => c === "failed A / HK").length).toBe(1);
  await app.press("id:leave-node");
  await app.waitUntil(() => !app.texts().includes("节点「A / HK」没有响应。"));
  expect(state.calls).toContain("leave A / HK");

  // It is no news once nothing goes through that node any more.
  state.failing = ["A / HK"];
  const text = "text:节点「A / HK」没有响应。";
  await app.clock!.runFor(100_000);
  await app.waitFor(text);
  state.groups = state.groups.map((g) => ({ ...g, now: g.now === "A / HK" ? "DIRECT" : g.now }));
  await app.clock!.runFor(5000);
  expect(app.layout(text)).toBeNull();
});

test("changes the kernel's options, and says when one is refused", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-settings");
  await app.press("id:settings-kernel");
  await app.press("id:edit-kernel");
  await app.waitFor("id:direct-dns");
  expect(app.texts()).not.toContain("代理 DNS");
  await app.clear("id:direct-dns");
  await app.press("id:save-kernel");
  await app.waitFor("text:DNS 地址格式错误");
  // It stands by the button, and what was typed outlives a look at another page.
  expect(app.layout("text:DNS 地址格式错误")!.y).toBeGreaterThan(app.layout("id:sniff")!.y);
  await app.press("id:page-logs");
  await app.press("id:page-settings");
  expect(app.texts()).toContain("有未保存的修改");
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
  await app.press("id:settings-kernel");
  await app.press("id:check-update");
  await app.waitFor("text:已是最新版本");
  state.update = { installed: "1.0.0", latest: "1.0.1", newer: true };
  await app.press("id:check-update");
  await app.press("id:install-update");
  await app.waitFor("text:更新完成");
  expect(app.texts()).toContain("sing-box v1.0.1");
});

test("leaves everything to the Yunfan that already runs", async () => {
  const { state, options } = backend();
  state.isOnly = false;
  let quits = 0;
  const desktop = { ...options.modules["nsh/desktop"], "Application.quit": () => void quits++ };
  const app = await open("./App.tsx", { ...options, modules: { ...options.modules, "nsh/desktop": desktop } });
  await app.clock!.runFor(5000);
  expect(quits).toBe(1);
  expect(state.calls).toEqual([]);
});

test("installs the first kernel before anything starts", async () => {
  const { state, options } = backend();
  state.update = { installed: "", latest: "1.2.0", newer: true };
  const app = await open("./App.tsx", options);
  await app.reopen();
  await app.press("id:step-install");
  await app.waitUntil(() => app.layout("id:step-install") === null);
  expect(state.update.installed).toBe("1.2.0");
  await app.press("id:toggle");
  await app.waitFor("text:运行中");
});

test("takes a new user from step to step", async () => {
  const { state, options } = backend();
  state.update = { installed: "", latest: "1.2.0", newer: true };
  const subscriptions = state.subscriptions;
  state.subscriptions = [];
  // The window comes by itself: without an icon in the Dock there would be nothing to see.
  const app = await open("./App.tsx", options);
  await app.waitFor("id:step-install");
  await app.press("id:step-install");
  await app.press("id:step-subscribe");
  await app.waitFor("id:add-url");
  state.subscriptions = subscriptions;
  await app.type("id:add-name", "B");
  await app.type("id:add-url", "https://b.example/token");
  await app.press("id:add");
  await app.press("id:start");
  await app.waitFor("text:没有接管流量，仅代理端口可用");
  await app.press("id:page-nodes");
  await app.press("id:step-system-proxy");
  await app.waitUntil(() => state.settings.systemProxy);
  await app.waitUntil(() => app.layout("id:step-system-proxy") === null);
  // Once through, it does not come back.
  await app.press("id:page-overview");
  await app.press("id:side-system-proxy");
  await app.waitUntil(() => !state.settings.systemProxy);
  expect(app.layout("id:step-system-proxy")).toBeNull();
});

test("tells outside the window that the kernel did not start, and shows it in the tray", async () => {
  const { state, options } = backend();
  state.settings.autoStart = true;
  const told: { id: string; title: string; body: string }[] = [];
  let tray: { menu: Menu[] } = { menu: [] };
  let isTaken = true;
  const desktop = { ...options.modules["nsh/desktop"], "Tray.set": (t: typeof tray) => void (tray = t) };
  const native: Native = {
    ...options.modules["app-native"],
    "Kernel.start": () => {
      if (isTaken)
        throw new Error("start inbound/mixed[mixed]: listen tcp 127.0.0.1:7890: bind: address already in use");
    },
  };
  const nsh = { "Notifications.show": (n: (typeof told)[number]) => void told.push(n) };
  const app = await open("./App.tsx", {
    ...options,
    modules: { "app-native": native, "nsh/desktop": desktop, nsh },
  });
  const line = () => tray.menu[0]!.label;
  await app.waitUntil(() => told.length === 1);
  expect(told[0]!.title).toBe("代理没有启动");
  expect(told[0]!.body).toContain("现在直接上网，不经过节点。端口 7890 被其他软件占用");
  expect(line()).toBe("内核出错，软件直接上网");
  expect(state.menuBar).toBe("off");
  // In the window the way to the port is beside the reason.
  await app.reopen();
  await app.press("id:page-logs");
  await app.press("id:change-port");
  await app.waitFor("id:port");
  isTaken = false;
  await app.press("id:retry");
  await app.waitUntil(() => line() === "运行中 · 没有接管流量");
  expect(state.menuBar).toBe("on");
  expect(told.length).toBe(1);
});

test("tells once of a new version of the app, and leads to it", async () => {
  const { state, options } = backend();
  const told: string[] = [];
  const nsh = { "Notifications.show": (n: { title: string; body: string }) => void told.push(`${n.title} ${n.body}`) };
  const app = await open("./App.tsx", { ...options, modules: { ...options.modules, nsh } });
  state.release = { version: "9.0.0", url: "https://releases.example/v9.0.0" };
  await app.clock!.runFor(2 * 60_000);
  expect(told).toEqual(["云帆有新版本 v9.0.0，点击后可以更新"]);
  await app.reopen();
  await app.press("id:page-settings");
  await app.press("id:settings-general");
  await app.press("id:see-release");
  expect(app.openedUrls()).toEqual(["https://releases.example/v9.0.0"]);
});

test("looks for a new version of the app when asked, and says how it went", async () => {
  const { state, options } = backend();
  let isOffline = true;
  const native: Native = {
    ...options.modules["app-native"],
    "Updates.app": () => {
      if (isOffline) throw new Error("连不上 GitHub");
      return state.release;
    },
  };
  const app = await open("./App.tsx", { ...options, modules: { ...options.modules, "app-native": native } });
  await app.reopen();
  await app.press("id:page-settings");
  await app.press("id:settings-general");
  await app.press("id:check-app");
  await app.waitFor("text:检查更新失败：连不上 GitHub");
  isOffline = false;
  await app.press("id:check-app");
  await app.waitFor("text:已是最新版本");
  state.release = { version: "9.0.0", url: "https://releases.example/v9.0.0" };
  await app.press("id:check-app");
  await app.waitFor("id:update-app");
  await app.waitFor("text:更新时云帆会重启，连接断开几秒。");
});

test("puts a new version of the app in its place, and stays as it was when that fails", async () => {
  const { state, options } = backend();
  const found = { version: "9.0.0", url: "https://releases.example/a.tar.gz", canInstall: true, shell: false };
  let isBroken = true;
  let installs = 0;
  let proceed = () => {};
  const updater = {
    checkForUpdate: () => found,
    downloadUpdate: () => new Promise<void>((done) => (proceed = done)),
    installAndRestart: () => {
      installs++;
      if (isBroken) throw new Error("the code signature is not valid");
    },
  };
  state.release = { version: "9.0.0", url: "https://releases.example/v9.0.0" };
  const app = await open("./App.tsx", { ...options, modules: { ...options.modules, "nsh/updater": updater } });
  await app.clock!.runFor(2 * 60_000);
  await app.reopen();
  await app.press("id:toggle");
  await app.waitFor("text:运行中");
  await app.press("id:page-settings");
  await app.press("id:settings-general");
  await app.press("id:update-app");
  await app.waitFor("text:正在连接 GitHub");
  expect(installs).toBe(0);
  proceed();
  await app.waitFor("text:没有更新：the code signature is not valid。云帆保持原样，也可以在“更新内容”里下载。");
  // Nothing waits any more for one to open.
  expect(state.calls.filter((c) => c === "opened" || c.startsWith("guard")).slice(-2)).toEqual([
    "guard 9.0.0",
    "opened",
  ]);
  // The next start is one of the user's, and has nothing to go on with.
  expect(app.storage()["restart.kept"]).toBe(undefined);
  isBroken = false;
  await app.press("id:update-app");
  await app.waitFor("text:正在连接 GitHub");
  proceed();
  await app.waitUntil(() => installs === 2);
  expect(JSON.parse(app.storage()["restart.kept"]!)).toEqual({ kernel: true, window: true });
});

test("tells of a version that did not open", async () => {
  const { state, options } = backend();
  const told: string[] = [];
  const nsh = { "Notifications.show": (n: { title: string; body: string }) => void told.push(`${n.title}：${n.body}`) };
  state.wentBack = "9.0.0";
  // The kernel ran before the update, and does again.
  const storage = { "restart.kept": JSON.stringify({ kernel: true, window: false }) };
  const app = await open("./App.tsx", { ...options, modules: { ...options.modules, nsh }, storage });
  await app.waitUntil(() => state.calls.includes("start"));
  await app.clock!.runFor(3000);
  await app.waitUntil(() => told.length > 0);
  // By now the next start is one of the user's.
  await app.waitUntil(() => app.storage()["restart.kept"] === undefined);
  expect(told[0]).toBe("已换回原来的版本：更新到 v9.0.0 后打不开，已换回原来的版本。可以反馈这个问题，或手动安装。");
});

test("follows the kernel while an update downloads", async () => {
  const { state, options } = backend();
  const told: string[] = [];
  let isGone = false;
  let finish = () => {};
  const native: Native = {
    ...options.modules["app-native"],
    "Kernel.poll": () => {
      if (isGone) throw new Error("fatal error: out of memory");
      return state.poll();
    },
    "Kernel.start": () => {
      isGone = false;
      state.calls.push("start");
    },
    "Updates.install": () => new Promise<void>((done) => (finish = done)),
  };
  const nsh = { "Notifications.show": (n: { title: string; body: string }) => void told.push(`${n.title}：${n.body}`) };
  const app = await open("./src/Preview.tsx", {
    ...options,
    modules: { ...options.modules, "app-native": native, nsh },
  });
  await app.press("id:toggle");
  await app.waitFor("text:运行中");
  state.update = { installed: "1.0.0", latest: "1.0.1", newer: true };
  await app.press("id:page-settings");
  await app.press("id:settings-kernel");
  await app.press("id:check-update");
  await app.press("id:install-update");
  await app.clock!.runFor(5000);
  expect(told).toEqual([]);
  // One that ends meanwhile is started again at once.
  isGone = true;
  await app.clock!.runFor(5000);
  expect(told).toEqual(["内核已自动重启：刚才异常退出：fatal error: out of memory"]);
  expect(app.texts()).not.toContain("更新完成");
  finish();
  await app.waitFor("text:更新完成");
  expect(kernelCalls(state.calls)).toEqual(["clean up", "start", "start"]);
});

test("lists, searches and adds rules", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-rules");
  await app.waitFor("text:a.example");
  await app.press("id:open-add");
  expect(app.texts()).toContain("直连");
  await app.press("id:rule-kind");
  await app.press("role:option[软件]");
  await app.clock!.runFor(200);
  await app.type("id:rule-value", "bad name");
  await app.press("id:add-rule");
  await app.waitFor("text:配置无效");
  await app.clear("id:rule-value");
  await app.type("id:rule-value", "WeChat");
  await app.type("id:new-note", "chat");
  await app.press("id:new-group");
  await app.press("role:option[Own]");
  await app.clock!.runFor(200);
  await app.press("id:add-rule");
  await app.waitFor("text:WeChat");
  expect(state.rules[0]).toMatchObject({ target: "DIRECT", note: "chat", group: "Own" });
  // The name of a rule set is chosen among those there are.
  await app.press("id:rule-kind");
  await app.press("role:option[规则集]");
  await app.clock!.runFor(200);
  await app.type("id:rule-set-search", "ad");
  await app.press("text:ads");
  await app.press("id:add-rule");
  await app.waitUntil(() => state.rules[0]!.simple?.kind === "rule_set");
  expect(state.rules[0]!.value).toBe("ads");
  await app.keyboard.press("mod+f");
  for (const key of "office") await app.keyboard.press(key);
  await app.waitFor("text:1 条，从上往下匹配");
  await app.clear("id:search");
});

test("sends a common service its own way", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-rules");
  await app.press("id:open-add");
  await app.press("id:rule-kind");
  await app.press("role:option[常用服务]");
  await app.press("id:add-rule");
  await app.waitFor("text:请选择服务");
  await app.press("id:rule-service");
  await app.press("role:option[Telegram]");
  await app.press("id:add-rule");
  await app.waitUntil(() => state.calls.includes("sets telegram,telegram-ip"));
  expect(state.rules[0]).toMatchObject({ value: "telegram", note: "Telegram" });
  await app.waitFor("text:telegram-ip");
  // What is typed for another kind is no service.
  await app.press("id:rule-kind");
  await app.press("role:option[域名]");
  await app.waitFor("id:rule-value");
});

test("goes directly for services that work so, and by a node for others", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.waitFor("text:运行中");
  await app.press("id:page-rules");
  await app.press("id:open-add");
  await app.press("id:rule-kind");
  await app.press("role:option[常用服务]");
  for (const [service, target] of [
    ["Netflix", "PROXY"],
    ["iCloud（直连）", "DIRECT"],
  ] as const) {
    await app.press("id:rule-service");
    await app.press(`role:option[${service}]`);
    await app.press("id:add-rule");
    await app.waitUntil(() => state.rules[0]!.note === service);
    expect(state.rules[0]!.target).toBe(target);
  }
});

test("adds many at once, or as one set", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-rules");
  await app.press("id:open-add");
  await app.press("id:add-many");
  await app.type("id:rule-value", "c.example\nd.example, e.example");
  await app.press("id:add-rule");
  await app.waitUntil(() => state.calls.includes("many domain_suffix c.example,d.example,e.example"));
  await app.waitFor("text:已添加 3 条规则，走「直连」，对新连接生效");
  await app.type("id:rule-value", "f.example\ng.example");
  await app.type("id:new-set-name", "work");
  await app.press("id:add-rule");
  await app.waitUntil(() => state.calls.includes("many domain_suffix f.example,g.example work"));
  // Not of a kind whose names may have spaces.
  await app.press("id:rule-kind");
  await app.press("role:option[软件]");
  await app.waitUntil(() => app.layout("id:add-many") === null);
});

test("lets a rule set come from another address", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-rules");
  await app.press("id:show-rule-sets");
  await app.press("id:set-more-cn");
  await app.press("role:menuitem[修改网址…]");
  await app.clear("id:edit-set-url");
  await app.type("id:edit-set-url", "b.example");
  await app.press("id:save-edit");
  await app.waitFor("text:网址应以 http:// 或 https:// 开头");
  await app.clear("id:edit-set-url");
  await app.type("id:edit-set-url", "https://b.example/cn.srs");
  await app.press("id:save-edit");
  await app.waitFor("text:https://b.example/cn.srs");
  expect(state.ruleSets.find((s) => s.name === "cn")!.url).toBe("https://b.example/cn.srs");
});

test("tells of a chosen node that is gone", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.waitFor("id:page-rules");
  await app.press("id:page-rules");
  state.lost = [{ group: "NODE", node: "A / TW", now: "A / HK" }];
  await app.clock!.runFor(5000);
  await app.waitFor("text:「NODE」选的节点「A / TW」已不在订阅里，现在改用「A / HK」。");
  // Another choice settles it.
  state.groups = state.groups.map((g) => (g.name === "NODE" ? { ...g, now: "A / JP" } : g));
  await app.clock!.runFor(2000);
  await app.waitUntil(() => app.layout("id:dismiss-lost") === null);
});

test("changes, moves and removes rules, and looks an address up", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-rules");
  await app.waitFor("text:a.example");
  const choose = async (rule: string, label: string) => {
    await app.press(`id:more-${rule}`);
    await app.press(`role:menuitem[${label}]`);
    // The menu fades out.
    await app.clock!.runFor(200);
  };
  await choose("a.example", "下移");
  // Behind the second, which is the last that can move.
  await app.waitUntil(() => state.calls.includes("move 0 null"));
  await choose("cn", "上移");
  await app.waitUntil(() => state.calls.includes("move 1 0"));
  await choose("cn", "移到本组最前");
  await choose("a.example", "移到本组最后");
  await app.waitUntil(() => state.calls.filter((c) => c === "move 0 null").length === 2);
  expect(state.calls.filter((c) => c === "move 1 0").length).toBe(2);
  // Among those a search found there is no telling where it would go.
  await app.type("id:search", "cn");
  await app.press("id:more-cn");
  await app.waitFor("role:menuitem[删除]");
  expect(app.layout("role:menuitem[移到本组最前]")).toBeNull();
  await app.keyboard.press("escape");
  await app.clock!.runFor(200);
  await app.clear("id:search");

  await choose("a.example", "修改条件和备注…");
  await app.waitFor("text:保存");
  await app.clear("id:rule-value");
  await app.type("id:rule-value", "b.example");
  await app.clear("id:edit-note");
  await app.type("id:edit-note", "the lab");
  await app.press("id:page-logs");
  await app.press("id:page-rules");
  await app.press("id:save-edit");
  await app.waitFor("text:b.example");
  expect(app.texts()).toContain("the lab");
  await choose("cn", "删除");
  await app.waitFor("text:已删除「cn」");
  expect(state.rules.length).toBe(2);
  await app.press("id:undo-remove");
  await app.waitUntil(() => state.calls.includes("put back 1"));

  await app.press("id:open-lookup");
  await app.press("id:find-way");
  await app.waitFor("text:请填写网址、域名或 IP");
  await app.type("id:lookup", "a.example");
  await app.press("id:find-way");
  await app.waitFor("text:命中「规则集 cn」，走「直连」");
});

test("shows rules in groups that collapse, move and change", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  const choose = async (id: string, ...labels: string[]) => {
    await app.press(`id:${id}`);
    for (const label of labels) await app.press(`role:menuitem[${label}]`);
    await app.clock!.runFor(200);
  };
  await app.press("id:page-rules");
  await app.waitFor("text:my machines");
  expect(app.texts()).toContain("2 条 · 全部直连");
  await app.press("id:rules-Own");
  await app.waitUntil(() => !app.texts().includes("a.example"));
  // A search shows what it finds in collapsed groups too.
  await app.type("id:search", "a.example");
  await app.waitFor("text:the office");
  await app.clear("id:search");
  await app.press("id:rules-more");
  await app.press("role:menuitem[全部展开]");
  await app.clock!.runFor(200);
  await app.waitFor("text:a.example");

  await choose("more-a.example", "移到分组", "Rest");
  await app.waitUntil(() => state.calls.includes("assign 0 Rest"));
  await choose("more-cn", "移到分组", "新分组…");
  await app.type("id:group-name", "Sites");
  await app.press("id:save-edit");
  await app.waitUntil(() => state.calls.includes("assign 1 Sites"));

  await choose("group-more-Own", "停用分组");
  await app.waitFor("text:已停用 · 2 条");
  expect(state.ruleGroups[0]!.on).toBe(false);
  await app.press("id:resume-Own");
  await app.waitFor("text:2 条 · 全部直连");
  expect(app.layout("id:resume-Own")).toBeNull();

  await choose("group-more-Own", "修改名称和说明…");
  await app.clear("id:group-name");
  await app.type("id:group-name", "Mine");
  await app.press("id:save-edit");
  await app.waitFor("text:Mine");
  expect(state.ruleGroups[0]).toEqual({ name: "Mine", detail: "my machines", on: true });
});

/** Groups A, B and C with a rule each, and one rule in none before C. */
function grouped(state: ReturnType<typeof backend>["state"]) {
  const rule = (value: string, group: string) => ({ ...state.rules[0]!, key: value, value, group, note: "" });
  state.rules = [
    rule("a.example", "A"),
    rule("b.example", "B"),
    rule("n.example", ""),
    rule("c.example", "C"),
    state.rules.at(-1)!,
  ];
  state.ruleGroups = ["A", "B", "C"].map((name) => ({ name, detail: `about ${name}`, on: true }));
}

test("keeps the groups in one place: their order, names, and whether they count", async () => {
  const { state, options } = backend();
  grouped(state);
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-rules");
  await app.press("id:show-groups");
  await app.waitFor("text:about C");
  expect(app.texts()).toContain("未分组");
  const order = () => app.texts().filter((t) => /^(A|B|C|未分组)$/.test(t));

  // Dragged past others, to before one and to after one.
  const height = app.layout("id:row-a.example")!.height;
  await app.drag("id:row-c.example", { x: 0, y: -3 * height });
  await app.waitUntil(() => state.calls.includes("group of c.example to 0"));
  await app.waitUntil(() => order().join() === "C,A,B,未分组");
  await app.drag("id:row-c.example", { x: 0, y: 2 * height + 8 });
  await app.waitUntil(() => state.calls.includes("group of c.example to 2"));
  // The same without the pointer.
  await app.press("id:group-more-C");
  await app.press("role:menuitem[移到最后]");
  await app.waitUntil(() => state.calls.includes("group of c.example to 3"));
  await app.clock!.runFor(200);
  await app.press("id:group-more-C");
  await expect(app.press("role:menuitem[下移]")).rejects.toMatchObject({ code: "ERR_NSH_TEST_DISABLED" });
  await app.press("id:group-more-C");
  await app.clock!.runFor(200);

  await app.press("id:on-A");
  await app.waitFor("text:已停用 · 1 条");
  await app.waitFor("text:已停用分组「A」，对新连接生效");
  await app.press("id:edit-B");
  await app.clear("id:group-name");
  await app.type("id:group-name", "Mine");
  await app.press("id:save-edit");
  await app.waitFor("text:Mine");
  app.onDialog(() => "删除");
  await app.press("id:group-more-A");
  await app.press("role:menuitem[删除分组和规则…]");
  await app.waitUntil(() => !state.rules.some((r) => r.group === "A"));

  // Its rules are a press away.
  await app.press("id:see-Mine");
  await app.waitFor("text:b.example");
  await app.waitFor("text:只显示分组「Mine」的规则");
  expect(app.texts()).not.toContain("n.example");
  await app.press("id:show-all-rules");
  await app.waitFor("text:n.example");
});

test("moves the part of a group that is meant, when others stand between", async () => {
  const { state, options } = backend();
  grouped(state);
  // As when one that ends is added, with a group moved before those that were there.
  state.rules = [{ ...state.rules[2]!, key: "t.example", value: "t.example", group: "C" }, ...state.rules];
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-rules");
  await app.press("id:show-groups");
  await app.waitFor("text:about A");
  const values = () => state.rules.map((r) => r.value).join(" ");
  const height = app.layout("id:row-a.example")!.height;
  // C stands first and last: its last part goes before B, and the first one stays.
  await app.drag("id:row-c.example", { x: 0, y: -2 * height - 8 });
  await app.waitUntil(() => state.calls.includes("group of c.example to 2"));
  await app.waitUntil(() => values().trim() === "t.example a.example c.example b.example n.example");
  await app.clock!.runFor(300);
  // Rules without a group can go past others too.
  await app.drag("id:row-n.example", { x: 0, y: -4 * height });
  await app.waitUntil(() => values().trim() === "n.example t.example a.example c.example b.example");
});

test("goes on with a group under its new name", async () => {
  const { state, options } = backend();
  grouped(state);
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-rules");
  await app.press("id:open-add");
  await app.type("id:rule-value", "new.example");
  await app.press("id:new-group");
  await app.press("role:option[B]");
  await app.press("id:new-group");
  await app.press("role:option[管理分组…]");
  await app.press("id:edit-B");
  await app.type("id:group-name", "2");
  await app.press("id:save-edit");
  await app.waitFor("text:B2");
  await app.press("id:show-rules");
  await app.press("id:add-rule");
  await app.waitUntil(() => state.rules.some((r) => r.value === "new.example"));
  expect(state.rules.find((r) => r.value === "new.example")!.group).toBe("B2");
});

test("begins a group with a new rule, and leads from there to all groups", async () => {
  const { state, options } = backend();
  grouped(state);
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-rules");
  await app.press("id:show-groups");
  await app.press("id:new-group");
  await app.type("id:rule-value", "new.example");
  await app.press("id:add-rule");
  await app.waitFor("text:请填写新分组的名称");
  expect(state.rules.some((r) => r.value === "new.example")).toBe(false);
  await app.type("id:new-group-name", " Fresh ");
  await app.press("id:add-rule");
  await app.waitUntil(() => state.rules[0]!.group === "Fresh");
  // The field goes with it, and what was chosen before stays when the form only leads elsewhere.
  await app.waitUntil(() => app.layout("id:new-group-name") === null);
  await app.type("id:rule-value", "next.example");
  await app.press("id:new-group");
  await app.press("role:option[管理分组…]");
  await app.waitFor("id:row-a.example");
  await app.press("id:show-rules");
  await app.press("id:new-group");
  await app.press("role:option[C]");
  await app.press("id:add-rule");
  await app.waitUntil(() => state.rules[0]!.value === "next.example");
  expect(state.rules[0]!.group).toBe("C");
});

test("shows how old the rule sets are, and updates them", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-rules");
  await app.press("id:show-rule-sets");
  await app.waitFor("text:更新于 2026-01-02 03:04");
  expect(app.texts()).toContain("更新失败：下载失败");
  const choose = async (set: string, label: string) => {
    await app.press(`id:set-more-${set}`);
    await app.press(`role:menuitem[${label}]`);
    await app.clock!.runFor(200);
  };
  await choose("ads", "更新");
  await app.waitFor("text:更新于 2026-02-03 04:05");
  expect(app.texts()).toContain("更新于 2026-01-02 03:04");
  await app.press("id:update-all-sets");
  await app.waitUntil(() => !app.texts().includes("更新于 2026-01-02 03:04"));
  await app.press("id:sets-interval");
  await app.press("role:option[每周更新]");
  await app.clock!.runFor(200);
  await app.waitUntil(() => state.settings.ruleSetMinutes === 10_080);
  state.denied = true;
  await app.press("id:sets-interval");
  await app.press("role:option[每天更新]");
  await app.waitFor("text:磁盘已满");
  state.denied = false;
  await app.press("id:open-add-set");
  await app.press("id:add-set");
  await app.waitFor("text:请填写规则集名称，不能有空格");
  await app.type("id:set-name", "spotify");
  await app.press("id:add-set");
  await app.waitFor("text:spotify");
  app.onDialog(() => "删除");
  await choose("cn", "删除…");
  await app.waitFor("text:还有 1 条规则在使用「cn」");
  await choose("spotify", "删除…");
  await app.waitUntil(() => state.ruleSets.length === 3);
  await app.press("id:show-rules");
  await app.waitFor("text:a.example");
});

test("puts the user's own rule sets first, and changes what is in them", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-rules");
  await app.press("id:show-rule-sets");
  await app.waitFor("text:自定义，2 条");
  // The comment is no condition.
  expect(app.texts()).toContain("+.a.example、b.example");
  expect(app.layout("text:own")!.y).toBeLessThan(app.layout("text:cn")!.y);
  // Those that are downloaded are nothing to write in.
  expect(app.layout("id:edit-set-cn")).toBe(null);

  await app.press("id:edit-set-own");
  await app.waitFor("id:set-text");
  await app.clear("id:set-text");
  await app.type("id:set-text", "c.example\n?");
  await app.press("id:save-edit");
  await app.waitFor("text:第 2 行：无法识别「?」");
  // What was typed stays, to be put right.
  expect(app.layout("id:set-text")).not.toBe(null);
  let asked = 0;
  app.onDialog((dialog) => {
    asked++;
    expect(dialog.title).toBe("放弃对规则集「own」的修改？");
    return "取消";
  });
  await app.keyboard.press("escape");
  await app.waitUntil(() => asked === 1);
  expect(app.layout("id:set-text")).not.toBe(null);
  await app.clear("id:set-text");
  await app.type("id:set-text", "# work\nc.example");
  await app.press("id:save-edit");
  await app.waitFor("text:自定义，1 条");
  expect(state.ruleSets.find((s) => s.name === "own")!.text).toBe("# work\nc.example");

  await app.press("id:open-add-set");
  await app.press("id:set-by-hand");
  await app.type("id:set-name", "work");
  await app.type("id:set-text", "+.d.example");
  await app.press("id:add-set");
  await app.waitFor("text:+.d.example");
  expect(app.layout("text:work")!.y).toBeLessThan(app.layout("text:cn")!.y);
});

test("shows all of a text that is cut in a hint of some lines", async () => {
  const { state, options } = backend();
  const url = `https://a.example/${"long-folder/".repeat(12)}cn.srs`;
  state.ruleSets = state.ruleSets.map((s) => (s.name === "cn" ? { ...s, url } : s));
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-rules");
  await app.press("id:show-rule-sets");
  await app.waitFor(`text:${url}`);
  const line = app.layout(`text:${url}`)!.height;
  await app.hover(`text:${url}`);
  await app.clock!.runFor(1000);
  await app.waitFor(`text:${url} >> nth=1`);
  const heights = [0, 1].map((n) => app.layout(`text:${url} >> nth=${n}`)!.height);
  expect(Math.max(...heights)).toBeGreaterThan(line);
});

test("tells how often rules are met, and which never are", async () => {
  const { options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-rules");
  await app.waitFor("text:1.2 万次");
  const choose = async (role: string, label: string) => {
    await app.press("id:rules-more");
    await app.press(`role:${role}[${label}]`);
    await app.clock!.runFor(200);
  };
  // One that can be checked starts where its neighbours do.
  await app.press("id:rules-more");
  await app.waitFor("text:只看没命中过的规则");
  expect(app.layout("text:只看没命中过的规则")!.x).toBe(app.layout("text:重新开始统计命中…")!.x);
  await app.press("id:rules-more");
  await app.clock!.runFor(200);
  await choose("menuitemcheckbox", "只看没命中过的规则");
  await app.waitFor("text:从 2026-01-01 08:00 起没有命中过的规则");
  expect(app.texts()).toContain("cn");
  expect(app.texts()).not.toContain("a.example");
  // The last rule is not counted, so it does not look idle.
  expect(app.texts()).not.toContain("以上都没有命中的流量");
  app.onDialog(() => "清零");
  await choose("menuitem", "重新开始统计命中…");
  await app.waitFor("text:a.example");
  await app.press("id:show-all-rules");
  await app.waitFor("text:以上都没有命中的流量");
});

test("sums the traffic by day, node and program", async () => {
  const { options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-connections");
  await app.press("id:show-traffic");
  await app.waitFor("text:按软件");
  expect(app.texts()).toContain("4.0 KB");
  expect(app.texts()).toContain("HK · A");
  expect(app.texts()).toContain("app9");
  expect(app.texts()).not.toContain("app10");
  expect(app.texts()).toContain("其他 4 个");
  expect(app.texts()).not.toContain("按日期");
  await app.press("id:traffic-range");
  await app.press("role:option[最近 7 天]");
  await app.waitFor("text:按日期");
  // The unit stands beside the number by itself.
  expect(app.texts()).toContain("28.0");
  app.onDialog(() => "清空");
  await app.press("id:clear-traffic");
  await app.waitFor("text:这段时间还没有流量，统计在云帆运行时进行。");
  await app.press("id:show-open");
});

test("sums the traffic of today by site, and routes one from there", async () => {
  const { state, options } = backend();
  const host = (host: string, node: string, download: number) => ({ host, node, upload: 0, download });
  state.hosts = [
    host("www.a.example.com", "DIRECT", 1024),
    host("cdn.a.example.com", "A / HK", 3072),
    host("203.0.113.7", "DIRECT", 2048),
  ];
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-connections");
  await app.press("id:show-traffic");
  await app.waitFor("text:按网站");
  // Those of one site are one line, and an address is no part of a name.
  const texts = app.texts();
  expect(texts.slice(texts.indexOf("example.com"))[1]).toBe("4.0 KB");
  expect(texts.indexOf("example.com")).toBeLessThan(texts.indexOf("203.0.113.7"));
  await app.press("id:share-example.com");
  await app.press("role:menuitem[直连]");
  await app.waitUntil(() => state.rules.some((r) => r.value === "example.com" && r.target === "DIRECT"));
  // Of the days before there are none.
  await app.press("id:traffic-range");
  await app.press("role:option[最近 7 天]");
  await app.waitFor("text:按日期");
  expect(app.texts()).not.toContain("按网站");
});

test("leaves a node that does not answer by itself, and comes back", async () => {
  const { state, options } = backend();
  state.settings.autoSwitch = true;
  let isDown = false;
  const native: Native = {
    ...options.modules["app-native"],
    "Kernel.comeBack": (switches: Switch[]) => {
      if (isDown) throw new Error("内核没有回应");
      state.calls.push(`back ${switches.map((s) => s.from)}`);
      return true;
    },
  };
  const app = await open("./src/Preview.tsx", { ...options, modules: { ...options.modules, "app-native": native } });
  await app.press("id:toggle");
  await app.waitFor("text:运行中");
  state.failing = ["A / HK"];
  const text = "text:节点「A / HK」没有响应，已自动改用「AUTO」，恢复后会切回来。";
  await app.clock!.runFor(3 * 60_000);
  await app.waitFor(text);
  expect(state.calls).toContain("leave A / HK");
  await app.clock!.runFor(5 * 60_000);
  expect(state.calls).not.toContain("back NODE");
  // What could not be undone is not forgotten.
  [state.answers, isDown] = [true, true];
  await app.clock!.runFor(4 * 60_000);
  await app.waitFor("text:没有切回「A / HK」");
  expect(app.layout(text)).not.toBeNull();
  isDown = false;
  await app.clock!.runFor(2 * 60_000);
  await app.waitUntil(() => state.calls.includes("back NODE"));
  expect(app.layout(text)).toBeNull();
});

test("leaves a node that failed before once the user lets it", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.waitFor("text:运行中");
  state.failing = ["A / HK"];
  await app.clock!.runFor(3 * 60_000);
  await app.waitFor("text:节点「A / HK」没有响应。");
  expect(state.calls).not.toContain("leave A / HK");
  await app.press("id:page-settings");
  await app.press("id:settings-kernel");
  await app.press("id:auto-switch");
  await app.clock!.runFor(2 * 60_000);
  await app.waitUntil(() => state.calls.includes("leave A / HK"));
  expect(state.calls.filter((c) => c === "failed A / HK").length).toBe(1);
});

test("answers the last question only", async () => {
  const { options } = backend();
  const answers = new Map<string, (way: { condition: string; path: string[] }) => void>();
  const native: Native = {
    ...options.modules["app-native"],
    "Rules.lookup": (text: string) => new Promise((done) => answers.set(text, done)),
  };
  const app = await open("./src/Preview.tsx", { ...options, modules: { ...options.modules, "app-native": native } });
  await app.press("id:page-rules");
  await app.press("id:open-lookup");
  await app.type("id:lookup", "a");
  await app.press("id:find-way");
  await app.waitUntil(() => answers.has("a"));
  await app.type("id:lookup", "b");
  await app.press("id:find-way");
  await app.waitUntil(() => answers.size === 2);
  const [first, second] = [...answers.values()];
  second!({ condition: "域名 b", path: ["DIRECT"] });
  await app.waitFor("text:命中「域名 b」，走「直连」");
  first!({ condition: "域名 a", path: ["REJECT"] });
  await app.clock!.runFor(1000);
  expect(app.texts()).toContain("命中「域名 b」，走「直连」");
});

test("keeps what is typed while a subscription is added", async () => {
  const { state, options } = backend();
  const add = options.modules["app-native"]["Subscriptions.add"]!;
  let go = () => {};
  const native: Native = {
    ...options.modules["app-native"],
    "Subscriptions.add": async (name: string, url: string) => {
      await new Promise<void>((done) => (go = done));
      return add(name, url);
    },
  };
  const app = await open("./src/Preview.tsx", { ...options, modules: { ...options.modules, "app-native": native } });
  await app.press("id:page-subscriptions");
  await app.press("id:open-add-subscription");
  await app.type("id:add-url", "https://b.example/token");
  await app.press("id:add");
  await app.clear("id:add-url");
  await app.type("id:add-url", "https://c.example/token");
  go();
  await app.waitUntil(() => state.subscriptions.length === 2);
  await app.clock!.runFor(1000);
  expect(app.layout("id:add-url")).not.toBeNull();
  await app.press("id:add");
  go();
  await app.waitUntil(() => state.subscriptions.length === 3);
  await app.waitUntil(() => app.layout("id:add-url") === null);
});

test("stays quick with hundreds of nodes", async () => {
  const { state, options } = backend();
  const nodes = Array.from({ length: 300 }, (_, i) => ({ name: `Air / Node ${i}`, delay: 1000 - i }));
  const group = (name: string, now: string, first: string[]) => ({
    name,
    selectable: true,
    bySpeed: false,
    locked: false,
    takesNodes: true,
    now,
    members: [...first.map((n) => ({ name: n })), ...nodes],
  });
  state.groups = [
    group("NODE", "Air / Node 0", []),
    group("PROXY", "NODE", ["NODE"]),
    ...Array.from({ length: 14 }, (_, i) => group(`Site ${i}`, "NODE", ["NODE"])),
  ];
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.press("id:page-nodes");
  await app.waitFor("id:all-NODE");
  // The one in use shows though it is the slowest.
  expect(app.layout("id:member-Air / Node 0")).not.toBeNull();
  // Every delay changes every second, as in a test of all nodes.
  for (let round = 1; round <= 10; round++) {
    const members = (g: Group) => g.members.map((m, i) => ({ ...m, delay: m.delay && 100 + ((i * round) % 700) }));
    state.groups = state.groups.map((g) => ({ ...g, members: members(g) }));
    await app.clock!.runFor(1000);
  }
  await app.type("id:search", "node 299");
  await app.waitUntil(() => app.layout("id:all-NODE") === null);
  await app.clear("id:search");
  await app.press("id:all-NODE");
  await app.waitFor("id:member-Air / Node 1");
  expect(app.layout("id:all-NODE")).toBeNull();
});

test("brings in the config of another program", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-settings");
  await app.press("id:settings-tools");
  await app.press("id:import-address");
  await app.type("id:import-url", "https://bad.example");
  await app.press("id:import-look");
  await app.waitFor("text:这不是 Clash 或 Surge 的配置");
  await app.press("id:import-address");
  await app.press("id:import-file");
  await app.waitFor("text:将从「other」添加 2 个节点、1 个策略组、45 条规则");
  expect(state.calls).toContain("look /tmp/other.json");
  // Each rule and group is there to look at before anything changes.
  await app.waitFor("text:域名 r0.example");
  expect(app.texts()).toContain("拦截");
  await app.type("id:import-search", "r44");
  await app.waitFor("text:域名 r44.example");
  expect(app.texts()).not.toContain("域名 r0.example");
  await app.press("id:import-groups");
  await app.waitFor("text:HK、JP");
  await app.press("id:import-skipped");
  await app.waitFor("text:SCRIPT,6");
  await app.press("id:cancel-import");
  await app.waitUntil(() => app.layout("id:add-import") === null);
  expect(state.calls).not.toContain("import");
  await app.press("id:import-file");
  await app.waitFor("id:add-import");
  expect(state.calls).not.toContain("import");
  await app.press("id:add-import");
  await app.waitFor("text:已从「other」添加 2 个节点、1 个策略组、44 条规则");
  await app.press("id:see-import");
  await app.waitFor("id:group-more-Own");
  app.onDialog(() => "删除");
  await app.press("id:group-more-Own");
  await app.press("role:menuitem[删除分组和规则…]");
  await app.waitUntil(() => state.rules.length === 1);
});

test("brings back the rules that come with the app", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  Object.assign(state.found, { name: "自带规则", ruleGroup: "", nodes: 0, sets: ["youtube"], skipped: [] });
  await app.press("id:page-rules");
  await app.press("id:rules-more");
  await app.press("role:menuitem[恢复自带规则…]");
  // The sets come later, so it needs no kernel.
  await app.waitFor("text:恢复自带规则：1 个策略组、1 个规则集、45 条规则");
  expect(app.layout("id:import-start")).toBe(null);
  await app.press("id:cancel-import");
  await app.waitUntil(() => app.layout("id:add-import") === null);
  expect(state.calls).not.toContain("import");
  await app.press("id:rules-more");
  await app.press("role:menuitem[恢复自带规则…]");
  await app.press("id:add-import");
  await app.waitFor("text:已从「自带规则」添加 1 个策略组、1 个规则集、44 条规则");
  expect(state.calls).toContain("import");
  await app.press("id:close-import");
  // Nothing to do when all are there.
  Object.assign(state.found, { groups: [], sets: [], rules: 0, ruleList: [] });
  await app.press("id:rules-more");
  await app.press("role:menuitem[恢复自带规则…]");
  await app.waitFor("text:自带规则都在，不需要恢复。");
  await expect(app.press("id:add-import")).rejects.toThrow("is disabled");
  await app.press("id:cancel-import");
  // Another order is something to do too.
  state.found.reorders = true;
  await app.press("id:rules-more");
  await app.press("role:menuitem[恢复自带规则…]");
  await app.waitUntil(() => app.texts().some((text) => text.includes("规则的顺序会改变")));
  await app.press("id:add-import");
  await app.waitFor("id:close-import");
});

test("brings in the rules that came along with a subscription", async () => {
  const { state, options } = backend();
  Object.assign(state.subscriptions[0]!, { rules: 312, groups: 8 });
  Object.assign(state.found, { rest: "Main", follows: true, picksByName: true, sets: [] });
  let isSlow = false;
  let goOn = () => {};
  const native: Native = {
    ...options.modules["app-native"],
    "Imports.lookInto": async (id: string) => {
      state.calls.push(`look into ${id}`);
      if (isSlow) await new Promise<void>((done) => (goOn = done));
      return state.found;
    },
  };
  const app = await open("./src/Preview.tsx", { ...options, modules: { ...options.modules, "app-native": native } });
  await app.press("id:page-subscriptions");
  await app.waitFor("text:自带 312 条规则…");
  await app.press("id:extras-A");
  await app.waitFor("text:其他流量改走「Main」");
  expect(state.calls).toContain("look into 1");
  expect(app.texts().some((t) => t.includes("节点会成为一个订阅，之后自动更新。有的策略组按现在的名称"))).toBe(true);
  await app.press("id:add-import");
  await app.waitUntil(() => state.calls.includes("import with the rest"));
  // The way back is in the settings, and not below.
  await app.waitFor("text:导入前的内容留了备份，可以在“设置 → 数据和工具 → 备份”中恢复。");
  await app.press("id:close-import");
  // Later they can come in anew, though nothing asks for it any more.
  Object.assign(state.subscriptions[0]!, { rules: 0, groups: 0, broughtIn: true });
  isSlow = true;
  await app.press("id:update-A");
  await app.press("id:subscription-more-A");
  await app.press("role:menuitem[重新导入规则和策略组…]");
  await app.waitFor("text:正在重新读取它的规则和策略组。");
  goOn();
  await app.waitFor("text:其他流量改走「Main」");
  expect(state.calls.filter((c) => c === "look into 1").length).toBe(2);
});

test("does not import rule sets without the kernel that downloads them", async () => {
  const { state, options } = backend();
  Object.assign(state.found, { rest: "Main", sets: ["a", "b", "c"] });
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-settings");
  await app.press("id:settings-tools");
  await app.press("id:import-file");
  await app.waitFor("text:需要先启动内核");
  await expect(app.press("id:add-import")).rejects.toMatchObject({ code: "ERR_NSH_TEST_DISABLED" });
  await app.press("id:import-start");
  await app.press("id:import-rest");
  await app.press("id:add-import");
  await app.waitUntil(() => state.calls.includes("import"));
});

test("lets a new user import rule sets before there is a node to download them through", async () => {
  const { state, options } = backend();
  Object.assign(state.found, { sets: ["a", "b", "c"] });
  state.subscriptions = [];
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-settings");
  await app.press("id:settings-tools");
  await app.press("id:import-file");
  await app.waitFor("id:add-import");
  expect(app.texts()).not.toContain("需要先启动内核");
  await app.press("id:add-import");
  await app.waitUntil(() => state.calls.includes("import"));
});

test("lets other devices of the network in", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  const says = (text: string) => app.waitUntil(() => app.texts().some((t) => t.includes(text)));
  const choose = async (label: string) => {
    await app.press("id:share");
    await app.press(`role:option[${label}]`);
    await app.clock!.runFor(300);
  };
  await app.press("id:page-settings");
  await app.press("id:settings-sharing");
  await choose("共享代理端口");
  await says("代理设为 192.168.1.5，端口 7890");
  await choose("作为网关（实验）");
  await app.waitFor("text:作为网关需要先开启 TUN 模式");
  expect(state.settings.share).toBe("proxy");
  await app.press("id:page-overview");
  await app.press("id:side-tun");
  await app.waitUntil(() => state.settings.tun);
  await app.press("id:page-settings");
  await choose("作为网关（实验）");
  await says("保持设备现在的地址不变");
  expect(app.layout("id:forward")).toBeNull();

  // The proxy port can ask for a password.
  await app.press("id:edit-login");
  await app.type("id:login-user", "tv");
  await app.press("id:save-login");
  await app.waitFor("text:请填写密码");
  await app.type("id:login-password", "secret");
  await app.press("id:save-login");
  await says("用户名 tv。");
  expect(app.layout("id:login-user")).toBeNull();
  app.onDialog(() => "移除");
  await app.press("id:clear-login");
  await says("没有密码。");

  // A restart of the Mac turns the forwarding off, and leaving the TUN makes it a proxy.
  state.settings.forwarding = false;
  await app.press("id:page-overview");
  await app.press("id:side-system-proxy");
  await app.press("id:page-settings");
  await app.press("id:forward");
  await app.waitUntil(() => state.settings.forwarding);
  await app.press("id:page-overview");
  await app.press("id:side-tun");
  await app.press("id:page-settings");
  await says("暂时不能作为网关");
});

test("sets a mode and a way for a network", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.press("id:page-settings");
  await app.waitUntil(() => app.texts().some((t) => t.includes("当前网络还没有设置。")));
  await app.press("id:add-network");
  await app.type("id:network-name", "公司");
  await app.press("id:save-network");
  await app.waitFor("text:请选择模式或线路");
  await app.press("id:network-mode");
  await app.press("role:option[全部直连]");
  await app.type("id:network-target-search", "直连");
  await app.press("role:option[直连]");
  await app.press("id:save-network");
  await app.waitFor("text:公司（当前网络）");
  expect(app.texts()).toContain("全部直连，「PROXY」使用「直连」");
  expect(state.networks).toEqual([{ router: state.router, name: "公司", mode: "direct", target: "DIRECT" }]);

  // Elsewhere it is one of the others, and the new network can have its own.
  state.router = "00:1b:0c:0d:0e:02";
  await app.clock!.runFor(5000);
  await app.waitFor("text:公司");
  await app.press("id:add-network");
  await app.waitFor("id:network-name");
  await app.press("id:cancel-network");
  await app.press("id:network-more-公司");
  app.onDialog(() => "删除");
  await app.press("role:menuitem[编辑…]");
  await app.waitFor("id:network-name");
  await app.press("id:network-more-公司");
  await app.press("role:menuitem[删除…]");
  await app.waitUntil(() => state.networks.length === 0);
  // Its draft goes along, and does not turn into that of a new one.
  await app.waitUntil(() => app.layout("id:network-name") === null);
});

test("adds a rule that ends", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-rules");
  await app.press("id:open-add");
  await app.type("id:rule-value", "b.example");
  await app.press("id:new-time");
  await app.press("role:option[1 小时]");
  expect(app.layout("id:new-group")).toBeNull();
  await app.press("id:add-rule");
  await app.waitFor("text:已添加「b.example」走「直连」，1 小时后自动恢复");
  await app.waitUntil(() => app.texts().some((t) => /^剩 (1 小时|59 分钟)$/.test(t)));
  await app.press("id:more-b.example");
  await app.press("role:menuitem[改为一直有效]");
  await app.waitUntil(() => !app.texts().some((t) => t.startsWith("剩 ")));
  expect(state.rules[0]!.until).toBeNull();
});

test("sends a device its own way", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  // Who lets no devices in has no view of them.
  await app.press("id:page-connections");
  expect(app.layout("id:show-devices")).toBeNull();
  state.settings.share = "proxy";
  await app.press("id:page-settings");
  await app.press("id:page-connections");
  await app.press("id:show-devices");
  const mac = "00:1b:0c:0d:0e:0f";
  const seen = {
    ip: "192.168.1.9",
    connections: 2,
    upload: 0,
    download: 2048,
    last: Date.now(),
    todayUpload: 0,
    todayDownload: 5 << 20,
  };
  state.devices = [{ key: mac, name: "", target: "", ...seen }];
  await app.press("id:open-share");
  await app.waitFor("id:share");
  await app.press("id:page-connections");
  await app.waitFor("text:192.168.1.9");
  expect(app.texts()).toContain("2 个连接");
  await app.press(`id:device-target-${mac}`);
  await app.press("role:option[拦截]");
  await app.waitUntil(() => state.devices[0]!.target === "REJECT");
  await app.press(`id:device-more-${mac}`);
  await app.press("role:menuitem[改名…]");
  await app.type("id:device-name", "客厅电视");
  await app.press("id:save-name");
  await app.waitFor("text:客厅电视");
  expect(state.devices[0]).toMatchObject({ name: "客厅电视", target: "REJECT" });

  // Its connections have no program, so they show who it is.
  state.poll = () => ({
    upload: 0,
    download: 0,
    uploadRate: 0,
    downloadRate: 0,
    connections: [{ ...connection, process: "", source: "192.168.1.9:5000" }],
  });
  await app.press("id:toggle");
  await app.press("id:show-open");
  await app.waitFor("text:客厅电视");
});

test("gives a port a way of its own", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-settings");
  await app.press("id:settings-sharing");
  await app.press("id:add-port");
  await app.waitFor("id:port-number");
  await app.press("id:save-port-way");
  await app.waitFor("text:请选择线路");
  await app.type("id:port-target-search", "JP");
  await app.press("role:option[A / JP]");
  await app.type("id:port-note", "work");
  await app.press("id:save-port-way");
  await app.waitFor("text:127.0.0.1:7901");
  expect(state.ports).toEqual([
    { port: 7901, target: "A / JP", note: "work", rules: [], user: "", to: "", down: 0, up: 0, taken: false },
  ]);
  expect(app.texts()).toContain("work，走「A / JP」");
  expect(app.layout("id:port-number")).toBeNull();

  await app.press("id:show-extension");
  await app.waitUntil(() => app.texts().some((t) => t.includes("加载已解压的扩展程序")));
  expect(state.calls).toContain("extension");

  const choose = async (label: string) => {
    await app.press("id:port-more-7901");
    await app.press(`role:menuitem[${label}]`);
    await app.clock!.runFor(300);
  };
  await choose("编辑…");
  await app.clear("id:port-number");
  await app.type("id:port-number", "7950");
  await app.press("id:port-more-options");
  await app.type("id:port-user", "me");
  await app.press("id:save-port-way");
  await app.waitFor("text:请填写密码");
  await app.type("id:port-password", "secret");
  await app.type("id:port-down", "2.5M");
  // Its own rules, of which an empty one is none.
  await app.press("id:add-port-rule");
  await app.type("id:rule-value", "a.example");
  await app.press("id:add-port-rule");
  await app.press("id:save-port-way");
  await app.waitFor("text:127.0.0.1:7950");
  const rules = [{ kind: "domain_suffix", value: "a.example", target: "DIRECT" }];
  expect(state.ports).toEqual([
    { port: 7950, target: "A / JP", note: "work", rules, user: "me", to: "", down: 2.5, up: 0, taken: false },
  ]);
  expect(app.texts()).toContain("work，先按自己的 1 条规则，其余走「A / JP」，需要密码，限速下载 2.5 Mbps");

  app.onDialog(() => "删除");
  await app.press("id:port-more-7950");
  await app.press("role:menuitem[删除…]");
  await app.waitUntil(() => state.ports.length === 0);
});

test("says when the way of a port is gone", async () => {
  const { state, options } = backend();
  state.ports = [{ port: 7901, target: "A / old", note: "", rules: [], user: "", to: "", down: 1, up: 0, taken: true }];
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-settings");
  await app.press("id:settings-sharing");
  await app.waitFor("text:「A / old」已不存在，连接会被拒绝，限速下载 1 Mbps");
  expect(app.texts().join()).toContain("端口被其他软件占用，现在连不上");
});

test("makes, changes and removes policy groups", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.press("id:page-nodes");
  await app.waitFor("id:nodes-more");
  await app.press("id:nodes-more");
  await app.press("role:menuitem[新建策略组…]");
  await app.clock!.runFor(300);
  await app.waitFor("text:现在有 2 个节点：A / HK、A / JP");
  await app.press("id:save-policy");
  await app.waitFor("text:请填写策略组名称");
  await app.type("id:policy-name", "香港");
  await app.press("id:policy-by-delay");
  await app.press("id:region-HK");
  await app.waitFor("text:现在有 1 个节点：A / HK");
  await app.type("id:policy-keyword", "IPLC");
  await app.press("id:include-DIRECT");
  await app.press("id:save-policy");
  await app.waitFor("id:policy-more-香港");
  const made = state.policies.at(-1)!;
  expect(made).toMatchObject({ name: "香港", choice: "delay", members: ["DIRECT"] });
  expect(made.nodes!.pattern).toMatch(/^\(\?i\)\(\?:香港.*\|IPLC$/);

  // One can go by the download too, which costs traffic.
  await app.press("id:nodes-more");
  await app.press("role:menuitem[新建策略组…]");
  await app.type("id:policy-name", "Fast");
  await app.press("id:policy-by-speed");
  await app.waitUntil(() => app.texts().some((t) => t.includes("每天约用 100 MB")));
  await app.press("id:save-policy");
  await app.waitFor("text:A / HK（下载最快）");
  await app.waitFor("text:下载 2.0 MB/s");

  // What was saved comes back as it was put in.
  const choose = async (group: string, label: string) => {
    await app.press(`id:group-${group}`);
    await app.press(`id:policy-more-${group}`);
    await app.press(`role:menuitem[${label}]`);
    await app.clock!.runFor(200);
  };
  await choose("香港", "编辑策略组…");
  await app.waitFor("id:policy-keyword");
  await app.clear("id:policy-keyword");
  await app.press("id:region-HK");
  await app.press("id:save-policy");
  await app.waitUntil(() => state.policies.at(-1)!.name === "香港" && state.policies.at(-1)!.nodes!.pattern === "");

  app.onDialog(() => "删除");
  await choose("NODE", "删除…");
  await app.waitFor("text:还有策略组「PROXY」在使用「NODE」");
  await choose("香港", "删除…");
  await app.waitUntil(() => state.groups.every((g) => g.name !== "香港"));
});

test("finds nodes by their names", async () => {
  const app = await open("./src/Preview.tsx", backend().options);
  await app.press("id:toggle");
  await app.press("id:page-nodes");
  await app.waitFor("id:member-A / JP");
  await app.type("id:search", "jp");
  await app.waitUntil(() => !app.texts().includes("PROXY"));
  expect(app.texts()).toContain("NODE");
  expect(app.texts()).toContain("JP");
  await app.type("id:search", "xyz");
  await app.waitFor("text:没有符合「jpxyz」的节点");
  await app.press("id:clear-search");
  await app.waitFor("id:member-A / JP");
});

test("changes the port and the delay test", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-settings");
  await app.clear("id:port");
  await app.type("id:port", "80a");
  await app.press("id:save-port");
  await app.waitFor("text:端口应在 1024 到 65535 之间");
  await app.type("id:port", "81");
  await app.press("id:save-port");
  await app.waitUntil(() => state.settings.port === 8081);
  // The system's proxy names the port, so it follows.
  await app.waitUntil(() => state.calls.at(-1) === "no proxy");
  await app.press("id:settings-kernel");
  await app.press("id:edit-delay-test");
  await app.waitFor("id:test-interval");
  await app.clear("id:test-interval");
  await app.type("id:test-interval", "600");
  await app.press("id:save-delay-test");
  await app.waitUntil(() => state.delayTest.interval === 600);
  expect(state.delayTest.url).toBe("https://t.example");
});

test("counts the time to connect in a delay, and tests all nodes anew", async () => {
  const { state, options } = backend();
  let tests = 0;
  const native = options.modules["app-native"] as Native;
  const testAll = native["Kernel.test"]!;
  native["Kernel.test"] = (group?: string | null) => {
    if (group === null) tests++;
    return testAll(group);
  };
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-settings");
  await app.press("id:settings-kernel");
  await app.press("id:delay-connects");
  await app.waitUntil(() => state.settings.delayConnects);
  // Without a kernel there is nothing to test with.
  expect(tests).toBe(0);
  await app.press("id:toggle");
  await app.waitFor("text:运行中");
  const before = tests;
  await app.press("id:delay-round-trip");
  await app.waitUntil(() => !state.settings.delayConnects && tests === before + 1);
});

test("tells when the traffic of a subscription runs out", async () => {
  const { state, options } = backend();
  const at = new Date(Date.now() + 5 * 24 * 60 * 60_000);
  const day = [at.getFullYear(), at.getMonth() + 1, at.getDate()].map((n) => String(n).padStart(2, "0")).join("-");
  Object.assign(state.subscriptions[0]!, { runsOut: at.getTime(), notices: ["剩余流量：60 GB", "官网 a.example"] });
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-subscriptions");
  await app.waitFor(`text:已用 1.0 KB / 2.0 KB，还剩 1.0 KB，照最近的用量，流量约 ${day} 用完`);
  await app.waitFor("text:服务商的公告：剩余流量：60 GB · 官网 a.example");
});

test("takes nodes put in by hand, and tells what a subscription needs", async () => {
  const { state, options } = backend();
  Object.assign(state.subscriptions[0]!, { used: 2000, expire: Date.parse("2020-01-01T00:00:00") });
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-subscriptions");
  await app.waitFor("text:已用 2.0 KB / 2.0 KB，还剩 48 B，已在 2020-01-01 到期");
  await app.press("id:open-add-subscription");
  await app.press("id:by-hand");
  await app.type("id:add-name", "Own");
  await app.press("id:add");
  await app.waitFor("text:没有识别到节点");
  await app.type("id:node-links", "trojan://p@h.example:443#one");
  await app.press("id:add");
  await app.waitFor("text:手动添加的节点");
  // There is nothing to download again.
  expect(app.layout("id:update-Own")).toBeNull();
  await app.press("id:subscription-more-Own");
  await app.press("role:menuitem[编辑…]");
  await app.clock!.runFor(300);
  await app.type("id:node-links", "trojan://p@h.example:443#two");
  await app.press("id:save-edit");
  await app.waitUntil(() => state.subscriptions[1]!.nodes.length === 2);
  await app.press("id:nodes-Own");
  app.onDialog(() => "删除");
  await app.press("id:remove-node-one");
  await app.waitUntil(() => state.subscriptions[1]!.nodes.length === 1);
  expect(state.subscriptions[1]!.nodes[0]!.name).toBe("two");
});

test("tells once of what needs the user, and again when it comes back", async () => {
  const { state, options } = backend();
  const told: string[] = [];
  const nsh = { "Notifications.show": (n: { title: string; body: string }) => void told.push(`${n.title} ${n.body}`) };
  const app = await open("./src/Preview.tsx", { ...options, modules: { ...options.modules, nsh } });
  const subscription = state.subscriptions[0]!;
  // Not frame by frame: what is looked at each second would take most of the time of all tests.
  const hours = (n: number) => app.clock!.fastForward(n * 60 * 60_000);
  await hours(0.1);
  expect(told).toEqual([]);
  Object.assign(subscription, { failures: 3, used: 2000 });
  state.ruleSets[1]!.failures = 5;
  await hours(1);
  expect(told).toEqual([
    "订阅「A」 连续 3 次更新失败；流量还剩 48 B",
    "规则集没有更新 1 个规则集连续更新失败，仍在使用之前的版本",
  ]);
  subscription.failures = 0;
  await hours(1);
  subscription.failures = 4;
  await hours(1);
  expect(told.slice(2)).toEqual(["订阅「A」 连续 4 次更新失败"]);
});

test("asks before typed text is lost, and closes on Escape", async () => {
  const app = await open("./src/Preview.tsx", backend().options);
  const asked: string[] = [];
  let answer = "取消";
  app.onDialog((dialog) => {
    asked.push(dialog.title ?? "");
    return answer;
  });
  await app.press("id:toggle");
  await app.press("id:page-nodes");
  await app.waitFor("id:nodes-more");
  await app.press("id:nodes-more");
  await app.press("role:menuitem[新建策略组…]");
  await app.clock!.runFor(300);
  await app.waitFor("id:policy-name");
  await app.type("id:policy-name", "typed");
  // The same editor stays, another asks first.
  await app.press("id:nodes-more");
  await app.press("role:menuitem[新建策略组…]");
  await app.clock!.runFor(300);
  expect(asked).toEqual([]);
  await app.keyboard.press("escape");
  await app.waitUntil(() => asked.length === 1);
  expect(asked[0]).toBe("放弃对新策略组的修改？");
  expect(app.layout("id:policy-name")).not.toBeNull();
  answer = "放弃修改";
  await app.keyboard.press("escape");
  await app.waitUntil(() => app.layout("id:policy-name") === null);

  await app.press("id:page-rules");
  await app.waitFor("text:a.example");
  const edit = async (rule: string, label: string) => {
    await app.press(`id:more-${rule}`);
    await app.press(`role:menuitem[${label}]`);
    await app.clock!.runFor(200);
  };
  // Nothing was changed, so nothing is asked.
  await edit("a.example", "修改条件和备注…");
  await app.keyboard.press("escape");
  await app.waitUntil(() => app.layout("id:edit-note") === null);
  expect(asked.length).toBe(2);
  await edit("a.example", "修改条件和备注…");
  await app.type("id:edit-note", "x");
  answer = "取消";
  await edit("cn", "修改备注…");
  expect(asked[2]).toBe("放弃对规则「域名 a.example」的修改？");
  expect(app.layout("id:rule-value")).not.toBeNull();

  // The longest form of all, by the key and by the button that opened it.
  await app.press("id:page-settings");
  await app.press("id:settings-sharing");
  await app.press("id:add-port");
  await app.waitFor("id:port-note");
  await app.type("id:port-note", "x");
  await app.keyboard.press("escape");
  await app.waitUntil(() => asked[3] === "放弃对新端口的修改？");
  await app.press("id:add-port");
  await app.waitUntil(() => asked.length === 5);
  expect(app.layout("id:port-note")).not.toBeNull();
  answer = "放弃修改";
  await app.press("id:add-port");
  await app.waitUntil(() => app.layout("id:port-note") === null);
});

test("asks the same of each form, by whatever closes it", async () => {
  const { state, options } = backend();
  Object.assign(state.settings, { share: "proxy", shareUser: "tv" });
  const seen = { connections: 0, upload: 0, download: 0, last: Date.now(), todayUpload: 0, todayDownload: 0 };
  state.devices = ["8", "9"].map((n) => ({ key: n, ip: `192.168.1.${n}`, name: "", target: "", ...seen }));
  const app = await open("./src/Preview.tsx", options);
  const asked: string[] = [];
  let answer = "取消";
  app.onDialog((dialog) => {
    asked.push(dialog.title ?? "");
    return answer;
  });
  const isOpen = (field: string) => app.layout(`id:${field}`) !== null;
  /** Neither way loses `field` without a word, and both close it once the user says so. */
  const guards = async (field: string, openForm: () => Promise<unknown>, again: () => Promise<unknown>) => {
    for (const close of [() => app.keyboard.press("escape"), again]) {
      await openForm();
      await app.waitFor(`id:${field}`);
      await app.type(`id:${field}`, "x");
      const before = asked.length;
      answer = "取消";
      await close();
      await app.waitUntil(() => asked.length === before + 1);
      expect(isOpen(field)).toBe(true);
      answer = "放弃修改";
      await close();
      await app.waitUntil(() => asked.length === before + 2);
      await app.clock!.runFor(300);
      // Another of its kind is open now, with nothing typed in it.
      if (isOpen(field)) await app.keyboard.press("escape");
      await app.waitUntil(() => !isOpen(field));
      expect(asked.length).toBe(before + 2);
    }
  };
  await app.press("id:page-settings");
  await app.press("id:settings-sharing");
  const login = () => app.press("id:edit-login");
  await guards("login-password", login, login);

  await app.press("id:page-connections");
  await app.press("id:show-devices");
  const rename = async (key: string) => {
    await app.press(`id:device-more-${key}`);
    await app.press("role:menuitem[改名…]");
    await app.clock!.runFor(300);
  };
  await guards(
    "device-name",
    () => rename("8"),
    () => rename("9"),
  );

  await app.press("id:page-subscriptions");
  const edit = async () => {
    await app.press("id:subscription-more-A");
    await app.press("role:menuitem[编辑…]");
    await app.clock!.runFor(300);
  };
  const escape = () => app.keyboard.press("escape");
  await guards("edit-url", edit, escape);
  expect([...new Set(asked)].length).toBe(3);
});

test("closes what is in front on Escape, and leaves the form behind it", async () => {
  const { state, options } = backend();
  state.settings.agent = "control";
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.waitFor("text:运行中");
  await app.press("id:page-rules");
  await app.press("id:open-add");
  await app.type("id:rule-value", "typed.example");
  // It comes up by itself, over whatever the user does.
  state.proposal = { id: 1, reason: "", changes: ["删除「域名 a.example」"], closesConnections: false };
  await app.waitFor("id:decline-changes");
  await app.keyboard.press("escape");
  await app.waitUntil(() => app.layout("id:decline-changes") === null);
  expect(app.layout("id:rule-value")).not.toBeNull();
  await app.keyboard.press("escape");
  await app.waitUntil(() => app.layout("id:rule-value") === null);
});

test("ends only the editor whose change is made", async () => {
  const { state, options } = backend();
  let goOn = () => {};
  const native: Native = {
    ...options.modules["app-native"],
    "RuleSets.setUrl": () => new Promise<void>((done) => (goOn = done)),
  };
  const app = await open("./src/Preview.tsx", { ...options, modules: { ...options.modules, "app-native": native } });
  await app.press("id:page-rules");
  await app.press("id:show-rule-sets");
  await app.press("id:set-more-cn");
  await app.press("role:menuitem[修改网址…]");
  await app.clock!.runFor(300);
  await app.type("id:edit-set-url", "x");
  await app.press("id:save-edit");
  // What goes on cannot be called off, but another form can be opened after a question.
  await expect(app.press("id:cancel-edit")).rejects.toMatchObject({ code: "ERR_NSH_TEST_DISABLED" });
  app.onDialog(() => "放弃修改");
  await app.press("id:show-rules");
  await app.press("id:more-a.example");
  await app.press("role:menuitem[修改条件和备注…]");
  await app.waitFor("id:edit-note");
  await app.type("id:edit-note", "typed");
  goOn();
  await app.clock!.runFor(1000);
  expect(app.layout("id:edit-note")).not.toBeNull();
  expect(state.rules.length).toBe(3);
});

test("keeps the editor of a rule when others come before it", async () => {
  const { state, options } = backend();
  const [first, second, last] = state.rules as [
    (typeof state.rules)[0],
    (typeof state.rules)[0],
    (typeof state.rules)[0],
  ];
  state.rules = [{ ...first, key: '0:{"a"}' }, { ...second, key: '1:{"cn"}' }, last];
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-rules");
  await app.press("id:more-cn");
  await app.press("role:menuitem[修改备注…]");
  await app.waitFor("id:edit-note");
  await app.type("id:edit-note", "typed");
  state.rules = [{ ...second, key: '0:{"cn"}' }, last];
  await app.press("id:page-logs");
  await app.press("id:page-rules");
  await app.waitUntil(() => app.layout("id:more-a.example") === null);
  expect(app.value("id:edit-note")).toBe("typed");
  await app.press("id:save-edit");
  await app.waitUntil(() => state.rules[0]!.note === "typed");
  await app.waitUntil(() => app.layout("id:edit-note") === null);
});

test("leaves the form of another subscription open once one is saved", async () => {
  const { state, options } = backend();
  state.subscriptions.push({ ...state.subscriptions[0]!, id: "b", name: "B" });
  let goOn = () => {};
  const native: Native = {
    ...options.modules["app-native"],
    "Subscriptions.edit": () => new Promise<void>((done) => (goOn = done)),
  };
  const app = await open("./src/Preview.tsx", { ...options, modules: { ...options.modules, "app-native": native } });
  await app.press("id:page-subscriptions");
  await app.press("id:subscription-more-A");
  await app.press("role:menuitem[编辑…]");
  await app.clock!.runFor(300);
  await app.type("id:edit-name", "2");
  await app.press("id:save-edit");
  app.onDialog(() => "放弃修改");
  await app.press("id:subscription-more-B");
  await app.press("role:menuitem[编辑…]");
  await app.clock!.runFor(300);
  await app.type("id:edit-name", "3");
  const typed = app.value("id:edit-name");
  goOn();
  await app.clock!.runFor(1000);
  expect(app.value("id:edit-name")).toBe(typed);
});

test("leaves the case of a filter from another app alone", () => {
  const kept = (pattern: string) => patternOf(partsOf(pattern));
  for (const pattern of ["US|美国", "(?i)iplc", ""]) expect(kept(pattern)).toBe(pattern);
  expect(patternOf({ ...partsOf("US"), regions: ["HK"] }).startsWith("(?i)")).toBe(true);
  // What the user types takes either case.
  expect(patternOf({ ...partsOf(""), keyword: "iplc" })).toBe("(?i)iplc");
});

test("tells when nothing could start at login", async () => {
  const { state, options } = backend();
  state.settings.autoStart = true;
  const told: { title: string; body: string }[] = [];
  const nsh = { "Notifications.show": (n: (typeof told)[number]) => void told.push(n) };
  const native: Native = {
    ...options.modules["app-native"],
    "Kernel.cleanUp": () => {
      throw new Error("无法结束上次残留的内核");
    },
  };
  const app = await open("./App.tsx", { ...options, modules: { ...options.modules, "app-native": native, nsh } });
  await app.waitUntil(() => told.length === 1);
  expect(told[0]).toMatchObject({ title: "代理没有启动", body: "现在直接上网，不经过节点。无法结束上次残留的内核" });
});

test("tells what cannot be read, and not that there is nothing", async () => {
  const { options } = backend();
  const native: Native = {
    ...options.modules["app-native"],
    "Subscriptions.list": () => {
      throw new Error("订阅文件损坏");
    },
  };
  const modules = { ...options.modules, "app-native": native };
  const app = await open("./src/Preview.tsx", { ...options, modules });
  await app.waitFor("text:订阅文件损坏");
  await app.press("id:page-subscriptions");
  await app.waitFor("text:订阅文件损坏");
  expect(app.layout("id:go-import")).toBeNull();
  await app.press("id:page-nodes");
  await app.press("id:open-backups");
  await app.waitFor("id:restore");
});

test("leaves the system's proxy alone as a backup is exported", async () => {
  const { state, options } = backend();
  state.settings.systemProxy = true;
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-settings");
  await app.press("id:settings-tools");
  const before = state.calls.filter((c) => c === "proxy").length;
  await app.press("id:export");
  await app.press("id:save-backup");
  await app.waitFor("text:已导出。文件里有订阅链接和密码，不要发给别人。");
  expect(state.calls.filter((c) => c === "proxy").length).toBe(before);
});

test("keeps what was typed of a subscription while other pages show", async () => {
  const app = await open("./src/Preview.tsx", backend().options);
  await app.press("id:page-subscriptions");
  await app.press("id:subscription-more-A");
  await app.press("role:menuitem[编辑…]");
  await app.clock!.runFor(300);
  await app.type("id:edit-url", "https://new.example");
  await app.press("id:page-nodes");
  await app.press("id:page-subscriptions");
  await app.waitFor("id:edit-url");
  expect(app.value("id:edit-url")).toBe("https://new.example");
  await app.press("id:cancel-edit");
  await app.press("id:open-add-subscription");
  await app.type("id:add-name", "mine");
  await app.press("id:page-nodes");
  await app.press("id:page-subscriptions");
  expect(app.value("id:add-name")).toBe("mine");
});

test("forgets where an address goes once that may be another way", async () => {
  const app = await open("./src/Preview.tsx", backend().options);
  await app.press("id:page-rules");
  await app.press("id:open-lookup");
  const find = async () => {
    await app.type("id:lookup", "a");
    await app.press("id:find-way");
    await app.waitFor("id:way");
  };
  await find();
  await app.type("id:lookup", "b");
  await app.waitUntil(() => app.layout("id:way") === null);
  await find();
  await app.press("id:more-a.example");
  await app.press("role:menuitem[删除]");
  await app.waitUntil(() => app.layout("id:way") === null);
});

test("keeps the last of a connection that ends while it is looked at", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-connections");
  await app.press("id:toggle");
  await app.waitFor("text:a.example:443");
  await app.press("text:a.example:443");
  await app.waitFor("id:end-connection");
  const show = (connections: (typeof connection)[]) => {
    state.poll = () => ({ upload: 0, download: 0, uploadRate: 0, downloadRate: 0, connections });
  };
  show([{ ...connection, downloadTotal: 50 << 20 }]);
  await app.clock!.runFor(2000);
  const has = (part: string) => app.texts().some((text) => text.includes(part));
  expect(has("50.0 MB")).toBe(true);
  show([]);
  await app.clock!.runFor(2000);
  expect([has("50.0 MB"), has("结束时间"), app.layout("id:end-connection")]).toEqual([true, true, null]);
  const age = () => app.texts().find((text) => text.startsWith("2026-01-02 "));
  const before = age();
  await app.clock!.runFor(120_000);
  expect(age()).toBe(before);
});

test("tells of a change without moving the rules", async () => {
  const { options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-rules");
  await app.waitFor("text:cn");
  const place = (text: string) => app.layout(`text:${text}`)!.y;
  const first = place("a.example");
  await app.press("id:more-a.example");
  await app.press("role:menuitem[删除]");
  await app.waitFor("text:已删除「a.example」");
  await app.clock!.runFor(500);
  expect(place("cn")).toBe(first);
  // What can be undone waits for an answer.
  await app.clock!.runFor(60_000);
  await app.press("id:dismiss-done");
  await app.waitUntil(() => !app.texts().includes("已删除「a.example」"));
  await app.press("id:open-add");
  await app.type("id:rule-value", "WeChat");
  await app.press("id:add-rule");
  await app.waitFor("text:已添加「WeChat」走「直连」，对新连接生效");
  await app.clock!.runFor(6000);
  expect(app.texts()).not.toContain("已添加「WeChat」走「直连」，对新连接生效");
});

test("tests one node alone", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.press("id:page-nodes");
  await app.waitFor("id:member-A / JP");
  await app.rightClick("id:member-A / JP");
  await app.chooseMenuItem("测速");
  await app.waitUntil(() => state.calls.includes("ask A / JP"));
});

test("asks before the app quits with a kernel that runs", async () => {
  const { options } = backend();
  const app = await open("./App.tsx", options);
  await app.keyboard.press("mod+1");
  await app.waitUntil(() => app.window("main").state()?.focused === true);
  await app.press("id:toggle");
  await app.waitFor("text:运行中");
  const asked: string[] = [];
  app.onDialog((d) => (asked.push(d.title ?? ""), "取消"));
  await app.quitRequest();
  expect(asked).toEqual(["退出云帆？"]);
  expect(app.quit()).toBe(false);
  app.onDialog(() => "退出");
  await app.quitRequest();
  expect(app.quit()).toBe(true);
});

test("says when a node could not be chosen", async () => {
  const { options } = backend();
  const refuse = () => {
    throw new Error("内核没有回应");
  };
  const native: Native = { ...options.modules["app-native"], "Kernel.select": refuse };
  const app = await open("./src/Preview.tsx", { ...options, modules: { ...options.modules, "app-native": native } });
  await app.press("id:toggle");
  await app.press("id:page-nodes");
  await app.waitFor("id:member-A / JP");
  await app.press("id:member-A / JP");
  await app.waitFor("text:「NODE」没有切换到「A / JP」");
  expect(app.texts()).toContain("内核没有回应");
  await app.press("id:dismiss-failed");
  await app.waitUntil(() => !app.texts().includes("内核没有回应"));
});

const CHINESE = /[\u3000-\u303f\u4e00-\u9fff\uff00-\uffef]/;

test("speaks English on every page, and in its menus", async () => {
  const { state, options } = backend();
  // In the app these come from Rust, in the language in use.
  state.rules = state.rules.map((rule) => ({ ...rule, label: "Domain" }));
  let menus: Menu[] = [];
  const desktop = {
    ...options.modules["nsh/desktop"],
    "Menu.setApplicationMenu": (items: Menu[]) => {
      menus = items;
    },
  };
  const modules = { ...options.modules, "nsh/desktop": desktop };
  const app = await open("./App.tsx", { ...options, locale: "en-US", modules });
  await app.reopen();
  // What the kernel and the user name stays as it is; none of that is Chinese here but for one language.
  const left = () => app.texts().filter((text) => CHINESE.test(text) && text !== "中文");
  const look = async (...presses: string[]) => {
    for (const id of presses) await app.press(`id:${id}`);
    await app.wait(300);
    expect(left()).toEqual([]);
  };
  await look();
  await look("toggle");
  await app.waitFor("text:Running");
  await look("check-network");
  await look("close-check");
  await look("page-connections");
  await look("show-closed");
  await look("show-traffic");
  await look("page-subscriptions", "open-add-subscription");
  await look("page-logs", "log-problems");
  await look("page-rules", "open-add");
  await look("open-lookup");
  await look("page-settings");
  for (const section of ["network", "tailscale", "sharing", "kernel", "general", "tools"])
    await look(`settings-${section}`);
  const labels = (items: Menu[]): string[] => items.flatMap((i) => [i.label ?? "", ...labels(i.submenu ?? [])]);
  expect(labels(menus).filter((label) => CHINESE.test(label))).toEqual([]);
});

test("knows what the kernel says in either language", async () => {
  const at = "FATAL[0000] listen tcp 127.0.0.1:7890: bind: address already in use";
  for (const [locale, reason, advice] of [
    [
      "en-US",
      `${at} (the port is used by Other)`,
      "Port 7890 is used by Other. Quit it and retry, or choose another port.",
    ],
    ["zh-CN", `${at}（占用端口的是 Other）`, "端口 7890 被 Other 占用。退出它后重试，或换一个端口。"],
    ["en-US", "template.json is damaged", "Restore an earlier backup in Settings → Data & Tools → Backups."],
  ] as const) {
    const { options } = backend();
    const native: Native = {
      ...options.modules["app-native"],
      "Kernel.start": () => {
        throw new Error(reason);
      },
    };
    const app = await open("./src/Preview.tsx", {
      ...options,
      locale,
      modules: { ...options.modules, "app-native": native },
    });
    await app.press("id:toggle");
    await app.waitUntil(() => app.texts().some((text) => text.includes(advice)));
  }
});

test("changes the language at once, and finds settings by their names in both", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", { ...options, locale: "ja-JP" });
  // A language without words of its own gets English.
  await app.waitFor("text:Settings");
  await app.press("id:page-settings");
  await app.press("id:settings-general");
  await app.press("id:language-zh");
  await app.waitFor("text:设置");
  expect(state.settings.language).toBe("zh");
  expect(app.texts()).toContain("登录时打开云帆");
  await app.type("id:search", "system proxy");
  await app.waitFor("text:系统代理");
  await app.press("id:found-settingsPage.systemProxy");
  await app.press("id:settings-general");
  await app.press("id:language-en");
  await app.waitFor("text:Open Yunfan at login");
  await app.type("id:search", "开机");
  await app.waitFor("id:found-settingsPage.openAtLogin");
  await app.clear("id:search");
  await app.press("id:language-system");
  await app.waitFor("text:Match system");
});

test("hides a node, tells of its last tests, and makes a chain", async () => {
  const { state, options } = backend();
  state.history = [{ node: "A / HK", delays: [40, 0, 60] }];
  state.subscriptions[0]!.nodes.push(node("JP", "vless"));
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.waitFor("text:HK");
  await app.press("id:page-subscriptions");
  await app.press("id:nodes-A");
  await app.press("label:隐藏 JP");
  await app.waitFor("text:已隐藏 · vless");
  expect(state.subscriptions[0]!.nodes.at(-1)!.hidden).toBe(true);
  await app.press("label:恢复 JP");
  await app.waitUntil(() => !app.texts().includes("已隐藏 · vless"));
  await app.press("id:open-add-subscription");
  await app.press("id:by-chain");
  await app.press("id:chain-entry-input");
  await app.press("role:option[A / HK]");
  await app.press("id:chain-landing-input");
  await app.press("role:option[A / JP]");
  await app.type("id:chain-name", "两跳");
  await app.press("id:add-chain");
  await app.waitUntil(() => state.calls.includes("chain 两跳: A / HK > A / JP"));
});

test("brings back a node that was put in by hand and then hidden", async () => {
  const { state, options } = backend();
  const first = state.subscriptions[0]!;
  const nodes = [node("JP", "vless"), { ...node("KR", "vless"), hidden: true }];
  state.subscriptions.push({ ...first, id: "3", name: "own", host: "", manual: true, nodes });
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-subscriptions");
  await app.press("id:nodes-own");
  await app.waitFor("id:remove-node-JP");
  expect(app.layout("id:hide-node-JP")).toBeNull();
  await app.press("label:恢复 KR");
  await app.waitUntil(() => state.calls.includes("show KR"));
  await app.waitUntil(() => app.layout("id:hide-node-KR") === null);
});

test("hides the nodes a search finds, and updates all subscriptions", async () => {
  const { state, options } = backend();
  const first = state.subscriptions[0]!;
  for (let i = 1; i < 9; i++) first.nodes.push(node(`JP ${i}${i > 5 ? " V6" : ""}`, "vless"));
  state.subscriptions.push({ ...first, id: "2", name: "B", nodes: [], interval: null });
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-subscriptions");
  await app.press("id:nodes-A");
  await app.type("id:search-nodes-A", "V6");
  await app.waitFor("text:隐藏这 3 个节点");
  await app.press("id:hide-found-A");
  await app.waitUntil(() => state.calls.includes("hide JP 6 V6,JP 7 V6,JP 8 V6"));
  await app.waitFor("text:恢复这 3 个节点");
  await app.press("id:hide-found-A");
  await app.waitUntil(() => state.calls.includes("show JP 6 V6,JP 7 V6,JP 8 V6"));
  await app.press("id:update-all");
  await app.waitUntil(() => state.calls.includes("update all"));
});

test("locks a policy group", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.press("id:page-nodes");
  await app.waitFor("text:HK");
  await app.press("id:nodes-more");
  await app.press("role:menuitem >> nth=0");
  await app.type("id:policy-name", "AI");
  await app.press("id:policy-locked");
  await app.press("id:save-policy");
  await app.waitUntil(() => state.policies.at(-1)!.name === "AI");
  expect(state.policies.at(-1)!.locked).toBe(true);
});

test("says what a gateway lacks, what to type in, and who came", async () => {
  const { state, options } = backend();
  Object.assign(state.settings, { tun: true, authorized: true, share: "gateway", forwarding: true });
  state.gateway.ipv6 = true;
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.press("id:page-settings");
  await app.press("id:settings-sharing");
  await app.waitFor("text:255.255.255.0");
  expect(app.texts().some((t) => t.includes("设备的 IPv6 流量不经过云帆"))).toBe(true);
  expect(app.texts().some((t) => t.includes("在路由器上把它固定为 192.168.1.5"))).toBe(true);
  expect(app.texts().some((t) => t.includes("还没有设备连上"))).toBe(true);
  state.devices = [
    {
      key: "192.168.1.9",
      ip: "192.168.1.9",
      name: "电视",
      target: "",
      connections: 1,
      upload: 0,
      download: 0,
      last: Date.now(),
      todayUpload: 0,
      todayDownload: 5 << 20,
    },
  ];
  state.poll = () => ({
    upload: 0,
    download: 0,
    uploadRate: 0,
    downloadRate: 0,
    connections: [
      { ...connection, process: "", source: "192.168.1.9:5000" },
      { ...connection, id: "c2", host: "b.example:1" },
    ],
  });
  await app.waitUntil(() => app.texts().some((t) => t.includes("已有 1 个设备连上：电视")), { timeout: 8000 });
  await app.press("id:keep-awake");
  await app.waitUntil(() => !state.settings.keepAwake);
  await app.press("id:see-devices");
  await app.waitFor("text:今天 5.0 MB");
  await app.press("id:device-more-192.168.1.9");
  await app.press("role:menuitem[查看它的连接]");
  await app.waitFor("text:a.example:443");
  await app.waitUntil(() => !app.texts().includes("b.example:1"));
  await app.clear("id:search");
});

test("tells what a rule refused", async () => {
  const { state, options } = backend();
  state.closed = [{ ...connection, id: "blocked-1", chain: ["REJECT"], rule: "域名 ads.example", end: Date.now() }];
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.press("id:page-connections");
  await app.press("id:show-closed");
  await app.press("text:a.example:443");
  await app.waitFor("text:被规则拦截");
  await app.press("id:close-details");
  await app.press("id:show-open");
});

test("finds connections by a field, and holds the order under the pointer", async () => {
  const { state, options } = backend();
  const other = {
    ...connection,
    id: "c2",
    host: "curl.example:443",
    process: "Safari Web",
    network: "udp",
    download: 1,
  };
  let list = [connection, other];
  state.poll = () => ({ upload: 0, download: 0, uploadRate: 0, downloadRate: 0, connections: list });
  const app = await open("./src/Preview.tsx", { ...options, width: 1500 });
  await app.press("id:page-connections");
  await app.press("id:toggle");
  await app.waitFor("text:curl.example:443");
  const hosts = () => app.texts().filter((t) => t.endsWith(".example:443"));
  // At this width there is room for the protocol and the group too.
  expect(app.texts()).toContain("UDP");
  expect(app.texts()).toContain("PROXY · HK");
  await app.type("id:search", "app:curl");
  await app.waitUntil(() => hosts().join() === "a.example:443");
  await app.clear("id:search");
  await app.type("id:search", '软件:"safari web" -net:tcp');
  await app.waitUntil(() => hosts().join() === "curl.example:443");
  await app.clear("id:search");
  await app.press("id:sort-download");
  await app.press("id:sort-download");
  await app.waitUntil(() => hosts().join() === "a.example:443,curl.example:443");
  await app.hover("text:a.example:443");
  list = [connection, { ...other, download: 9_000_000 }];
  await app.waitUntil(() => app.texts().some((t) => t.includes("8.6 MB/s")));
  expect(hosts()[0]).toBe("a.example:443");
  expect(app.texts().some((t) => t.includes("顺序暂不更新"))).toBe(true);
  await app.press("label:断开 curl.example:443");
  expect(state.calls).toContain("close c2");
  await app.press("id:sort-download");
});

test("says what a connection ended over, and leads to its rule", async () => {
  const { state, options } = backend();
  state.closed = [{ ...connection, end: Date.now(), rule: "域名 a.example" }];
  state.failure = { problem: "timeout", reason: "dial tcp: i/o timeout" };
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-connections");
  await app.press("id:toggle");
  await app.press("id:show-closed");
  await app.press("text:a.example:443");
  await app.waitFor("text:超时：dial tcp: i/o timeout");
  await app.press("id:connection-rule");
  await app.waitFor("id:open-lookup");
  expect(app.texts()).not.toContain("超时：dial tcp: i/o timeout");
  await app.clear("id:search");
  await app.press("id:page-connections");
  await app.press("id:show-open");
});

test("names the rules that others take all from", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-rules");
  await app.press("id:rules-more");
  await app.press("role:menuitemcheckbox[只看被挡住的规则]");
  await app.waitFor("text:没有被挡住的规则");
  await app.press("id:show-all-rules");
  state.covered = [{ key: state.rules[0]!.key, by: ["域名 wide.example", "规则集 cn"] }];
  await app.press("id:rules-more");
  await app.press("role:menuitemcheckbox[只看被挡住的规则]");
  await app.waitFor("text:先命中：域名 wide.example、规则集 cn");
  await app.press("id:show-all-rules");
});

test("opens the usual sites, and says what those that fail have in common", async () => {
  const { state, options } = backend();
  const fail = {
    condition: "abroad",
    way: ["PROXY", "A / HK"],
    delay: null,
    problem: "timeout",
    reason: "i/o timeout",
  };
  state.visits = { "www.google.com": fail, "github.com": fail };
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.waitFor("text:HK");
  await app.press("id:check-network");
  await app.waitFor("text:节点不稳定");
  await app.press("id:check-sites");
  await app.waitFor("text:2 个网站打不开，都走「HK」，走它的网站没有一个能打开");
  expect(app.texts()).toContain("i/o timeout");
  await app.type("id:site-address", "nothing");
  await app.press("id:add-site");
  await app.waitFor("text:请填写网址或域名");
  await app.clear("id:site-address");
  await app.type("id:site-address", "https://My.example.com/x");
  await app.press("id:add-site");
  await app.waitFor("text:my.example.com");
  expect(state.calls).toContain("visit my.example.com");
  await app.press("label:移除 my.example.com");
  await app.waitUntil(() => !app.texts().includes("my.example.com"));
});

test("shows the last minute, what an update changed, and a report to copy", async () => {
  const { state, options } = backend();
  state.subscriptions = state.subscriptions.map((s) => ({
    ...s,
    news: { at: Date.now(), added: ["a", "b", "c", "d", "e", "f"], removed: [], renamed: [{ old: "x", new: "y" }] },
  }));
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.waitFor("text:HK");
  await app.press("id:page-connections");
  await app.press("id:show-traffic");
  // How fast it is, once the kernel runs.
  await app.waitFor("text:B/s");
  await app.press("id:page-subscriptions");
  await app.waitUntil(() => app.texts().some((t) => t.includes("新增 a、b、c、d、e 等 6 个；改名 x → y")));
  await app.press("id:page-settings");
  await app.press("id:settings-general");
  await app.press("id:diagnosis");
  await app.waitFor("text:Yunfan 0.1.0, <host>");
  await app.press("id:copy-report");
  await app.waitUntil(() => app.clipboard() === "Yunfan 0.1.0, <host>");
});

test("keeps the names of the user, and says which line is wrong", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-settings");
  await app.press("id:settings-kernel");
  await app.press("id:edit-names");
  await app.type("id:names", "wrong");
  await app.press("id:save-names");
  await app.waitFor("text:第 1 行：缺少 IP");
  await app.clear("id:names");
  await app.type("id:names", "nas.example 192.0.2.10");
  await app.press("id:save-names");
  await app.waitUntil(() => state.names === "nas.example 192.0.2.10");
});

test("sets every color for the dark appearance that the light one has", () => {
  const { light, dark } = theme.cssVars;
  expect(Object.keys(light).filter((name) => !(name in dark))).toEqual([]);
});

test("shows and filters the log", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-logs");
  await app.waitFor("text:sing-box started");
  await app.press("id:log-problems");
  await app.waitUntil(() => !app.texts().includes("sing-box started"));
  await app.waitFor("text:last week");
  expect(app.texts()).toContain("01-01 09:00:00");
  await app.press("id:log-app");
  await app.waitFor("text:内核已启动");
  expect(app.texts()).toContain("01-02 10:00:02");
  await app.press("id:log-all");
  await app.waitFor("text:dial timeout");
  await app.press("id:log-pause");
  const later = { date: "2026-01-02", time: "10:00:02", level: "ERROR", id: "", after: "", message: "later" };
  state.logs = [...state.logs, later];
  await app.wait(1500);
  expect(app.texts()).not.toContain("later");
  await app.press("id:log-pause");
  await app.waitFor("text:later");
  // One connection alone, with how long it had been there.
  await app.press("label:只看这个连接");
  await app.waitUntil(() => !app.texts().includes("later"));
  expect(app.texts()).toContain("5.0s");
  expect(app.texts()).toContain("1 行");
});

test("chooses a node and tests delays", async () => {
  const { state, options } = backend();
  state.mode = "global";
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-nodes");
  expect(app.texts()).toContain("启动内核后可以查看和切换节点。");
  await app.press("id:toggle");
  await app.waitFor("text:超时");
  // Leaving the rules out shows next to the state.
  expect(app.texts()).toContain("运行中 · 全局代理");
  state.mode = "rule";
  await app.waitFor("text:运行中");
  // A node stands under its subscription, and a group says where it leads.
  const inside = (id: string) => app.texts(`id:member-${id}`).join();
  expect(inside("A / JP")).toBe("JP超时");
  await app.press("id:group-PROXY");
  await app.waitFor("id:member-NODE");
  expect(inside("NODE")).toContain("当前：HK");
  expect(inside("DIRECT")).toBe("直连不经过节点");
  await app.press("id:group-NODE");
  await app.press("id:member-A / JP");
  expect(state.groups[1]!.now).toBe("A / JP");
  await app.press("id:test-NODE");
  await app.waitFor("text:100 ms");
  // The first one does not answer and is no longer in use, so it makes room.
  await app.waitFor("text:显示没有响应的 1 个节点");
  expect(app.layout("id:member-A / HK")).toBeNull();
});

test("leaves out nodes that do not answer until they do", async () => {
  const { state, options } = backend();
  let delays: Record<string, number> = { "A / HK": 0, "A / JP": 0, "A / US": 80 };
  const native: Native = {
    ...options.modules["app-native"],
    "Kernel.test": () => {
      const members = Object.entries(delays).map(([name, delay]) => ({ name, delay }));
      state.groups = state.groups.map((g) => (g.name === "NODE" ? { ...g, members: members as Group["members"] } : g));
    },
  };
  const app = await open("./src/Preview.tsx", { ...options, modules: { ...options.modules, "app-native": native } });
  await app.press("id:toggle");
  await app.press("id:page-nodes");
  // The one in use stays, whatever it does.
  await app.waitFor("text:显示没有响应的 1 个节点");
  expect(app.layout("id:member-A / HK")).not.toBeNull();
  expect(app.layout("id:member-A / JP")).toBeNull();
  await app.press("id:silent-NODE");
  await app.waitFor("id:member-A / JP");
  await app.press("id:silent-NODE");
  await app.waitUntil(() => app.layout("id:member-A / JP") === null);
  await app.type("id:search", "JP");
  await app.waitFor("id:member-A / JP");
  await app.clear("id:search");
  await app.waitUntil(() => app.layout("id:member-A / JP") === null);
  delays = { "A / HK": 60, "A / JP": 70, "A / US": 80 };
  await app.press("id:test-NODE");
  await app.waitFor("id:member-A / JP");
  // When none answers it is not the nodes.
  delays = { "A / HK": 0, "A / JP": 0, "A / US": 0 };
  await app.press("id:test-NODE");
  await app.waitUntil(() => app.texts().filter((t) => t === "超时").length > 2);
  expect(app.layout("id:member-A / US")).not.toBeNull();
});

test("puts fast nodes first and folds groups that are all alike", async () => {
  const { state, options } = backend();
  const member = (name: string, delay: number | null = null) => ({ name, delay });
  const follower = (name: string) => ({
    name,
    selectable: true,
    bySpeed: false,
    locked: false,
    takesNodes: false,
    now: "NODE",
    members: [member("NODE"), member("DIRECT")],
  });
  state.groups = [
    {
      name: "NODE",
      selectable: true,
      bySpeed: false,
      locked: false,
      takesNodes: true,
      now: "A / slow",
      members: [member("A / slow", 900), member("A / dead", 0), member("A / fast", 90)],
    },
    { ...follower("PROXY"), now: "DIRECT" },
    ...["TV", "AI", "Mail"].map(follower),
  ];
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.press("id:page-nodes");
  await app.press("id:group-NODE");
  await app.waitFor("id:member-A / fast");
  await app.clock!.runFor(1000);
  const order = () =>
    app
      .texts()
      .filter((t) => ["slow", "dead", "fast"].includes(t))
      .slice(-3);
  // Delays that change by themselves move nothing from under the pointer.
  state.groups = state.groups.map((g) =>
    g.name === "NODE" ? { ...g, members: [member("A / slow", 900), member("A / dead", 0), member("A / fast", 90)] } : g,
  );
  await app.clock!.runFor(2000);
  expect(order()).toEqual(["slow", "dead", "fast"]);
  // A test does: the mock gives 0, 100 and 200 ms.
  await app.press("id:test-NODE");
  await app.waitUntil(() => order().join() === "dead,fast,slow");
  await app.press("id:order-default");
  expect(order()).toEqual(["slow", "dead", "fast"]);

  expect(app.texts()).toContain("3 个策略组使用默认线路");
  // One the user changed stands on its own.
  expect(app.shows("id:group-PROXY")).toBe(true);
  expect(app.shows("id:group-TV")).toBe(false);
  await app.press("id:alike");
  expect(app.shows("id:group-TV")).toBe(true);
});

test("leads from the sidebar to where the node is chosen, and to the connections", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.waitFor("id:side-node");
  await app.press("id:page-nodes");
  // A group says which node it comes to in the end.
  await app.press("id:group-PROXY");
  await app.waitFor("text:NODE → HK");
  expect(app.shows("id:member-A / JP")).toBe(false);
  await app.type("id:search", "nothing like it");
  await app.press("id:side-speed");
  await app.waitFor("text:目标");
  await app.press("id:side-node");
  await app.waitFor("id:member-A / JP");
  expect(app.texts()).not.toContain("清除搜索");
  // With no choice left to the user, the page opens all the same.
  state.mainWay = "AUTO";
  await app.press("id:page-logs");
  await app.press("id:side-node");
  await app.waitFor("id:group-NODE");
});

test("lets groups that hold only others choose from the nodes", async () => {
  const { state, options } = backend();
  const follower = (name: string) => ({ ...state.groups[0]!, name });
  const followers = ["TV", "AI", "Mail"].map(follower);
  const toAuto = (g: Group) => ({ ...g, now: "AUTO", members: [{ name: "AUTO" }, ...g.members] });
  const withJP = (g: Group) => ({ ...g, members: [...g.members, { name: "A / JP" }] });
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.press("id:page-nodes");
  await app.waitFor("id:group-NODE");
  // What holds nodes, or chooses by itself, needs none.
  expect(app.layout("id:add-nodes-NODE")).toBe(null);
  await app.press("id:group-AUTO");
  await app.waitFor("id:test-AUTO");
  expect(app.layout("id:add-nodes-AUTO")).toBe(null);

  await app.press("id:group-PROXY");
  await app.press("id:add-nodes-PROXY");
  await app.waitUntil(() => app.layout("id:add-nodes-PROXY") === null);
  expect(state.calls).toContain("nodes for PROXY");
  // What it had comes before the nodes, so the way back is in sight.
  await app.press("id:test-PROXY");
  await app.clock!.runFor(1000);
  expect(app.texts().indexOf("不经过节点")).toBeLessThan(app.texts().indexOf("JP"));
  // The nodes start a line of their own.
  const [other, node] = ["DIRECT", "A / JP"].map((m) => app.layout(`id:member-${m}`)!);
  expect(node!.y).toBeGreaterThan(other!.y + other!.height);

  // The others at once, and only when the user agrees.
  state.groups = [...state.groups, ...followers];
  await app.waitFor("id:add-nodes-to-all");
  let answer = "取消";
  app.onDialog((dialog) => {
    expect(dialog.title).toBe("给 3 个策略组加入全部节点？");
    return answer;
  });
  await app.press("id:add-nodes-to-all");
  await app.clock!.runFor(200);
  expect(state.calls).not.toContain("nodes for TV,AI,Mail");
  answer = "加入节点";
  await app.press("id:add-nodes-to-all");
  await app.waitFor("id:group-TV");
  expect(state.calls).toContain("nodes for TV,AI,Mail");
  expect(app.layout("id:add-nodes-to-all")).toBe(null);

  // They hold the same nodes now, so a search shows those once.
  await app.press("id:alike");
  await app.type("id:search", "jp");
  await app.waitUntil(() => app.layout("id:member-A / HK") === null);
  expect(app.shows("id:group-NODE")).toBe(true);
  expect(app.shows("id:group-TV")).toBe(false);
  expect(app.texts()).toContain("4 个策略组使用默认线路");
  // Unless what else it finds chooses by itself, where there is nothing to press.
  state.groups = state.groups.filter((g) => g.name !== "NODE").map((g) => (g.selectable ? toAuto(g) : withJP(g)));
  await app.waitFor("id:group-TV");
});

test("keeps the button for nodes from groups that are made to hold some", async () => {
  const { state, options } = backend();
  const follower = (name: string) => ({ ...state.groups[0]!, name });
  // No node fits what TV is made to hold.
  state.groups = [...state.groups, { ...follower("TV"), takesNodes: true }, ...["AI", "Mail"].map(follower)];
  state.policies = [...state.policies, { name: "AI", choice: "user", members: ["NODE"], nodes: null, locked: false }];
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.press("id:page-nodes");
  await app.waitFor("id:add-nodes-to-all");
  await app.press("id:alike");
  await app.press("id:group-Mail");
  await app.waitFor("id:add-nodes-Mail");
  await app.press("id:group-TV");
  await app.waitFor("id:test-TV");
  expect(app.layout("id:add-nodes-TV")).toBe(null);
  await app.press("id:group-AI");
  // Nor is one changed behind its editor.
  await app.press("id:policy-more-AI");
  await app.press("role:menuitem[编辑策略组…]");
  await app.waitFor("id:policy-name");
  let title = "";
  app.onDialog((dialog) => {
    title = dialog.title ?? "";
    return "加入节点";
  });
  await app.press("id:add-nodes-to-all");
  await app.waitUntil(() => state.calls.includes("nodes for PROXY,Mail"));
  expect(title).toBe("给 2 个策略组加入全部节点？");
});

test("shows, adds, disables and removes subscriptions", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-subscriptions");
  await app.waitFor("text:2 个节点，1 个不可用 · 从未更新成功 · 每天更新");
  expect(app.texts()).toContain("已用 1.0 KB / 2.0 KB，还剩 1.0 KB");
  await app.press("id:nodes-A");
  await app.waitFor("text:不支持 ssr 协议");

  await app.press("id:open-add-subscription");
  await app.type("id:add-name", "B");
  await app.type("id:add-url", "b.example");
  await app.press("id:add");
  await app.waitFor("text:订阅链接应以 http:// 或 https:// 开头");
  await app.clear("id:add-url");
  await app.type("id:add-url", "https://b.example/token");
  await app.press("id:add");
  await app.waitFor("text:下载失败：连接超时");

  const choose = async (name: string, label: string) => {
    await app.press(`id:subscription-more-${name}`);
    await app.press(`role:menuitem[${label}]`);
    await app.clock!.runFor(300);
  };
  await choose("A", "编辑…");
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
  app.onDialog(() => "删除");
  await choose("机场", "删除…");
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
  await app.press("id:settings-kernel");
  await app.waitUntil(() => kernelCalls(state.calls).length === 4);
  expect(kernelCalls(state.calls)).toEqual(["clean up", "start", "stop", "start tun"]);

  // And gives it back, with the TUN that needs it.
  app.onDialog(() => "撤销授权");
  await app.press("id:revoke");
  await app.waitFor("id:authorize");
  expect([state.settings.tun, state.settings.authorized]).toEqual([false, false]);
  await app.waitUntil(() => kernelCalls(state.calls).length === 6);
  expect(kernelCalls(state.calls).slice(4)).toEqual(["stop", "start"]);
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
  await app.press("id:settings-general");
  await app.press("id:open-at-login");
  await app.waitUntil(() => state.openAtLogin);
});

test("opens the window from the menus, and again after it was closed", async () => {
  // The app itself, which starts without its window.
  const app = await open("./App.tsx", backend().options);
  expect(app.windowIds()).toEqual([]);
  const main = app.window("main");
  for (let round = 0; round < 2; round++) {
    await app.keyboard.press("mod+1");
    await app.waitUntil(() => main.state()?.focused === true);
    // Asked for while it is open, it stays.
    await app.keyboard.press("mod+1");
    expect(app.windowIds()).toEqual(["main"]);
    await main.pressClose();
    expect(main.state()).toBeNull();
  }
});

test("moves among nodes with the arrow keys without choosing one", async () => {
  const { state, options } = backend();
  state.settings.systemProxy = true;
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.press("id:page-nodes");
  await app.waitFor("id:member-A / JP");
  // From the search: all groups are one stop, then the two buttons of the one that shows, and all its nodes.
  await app.keyboard.press("mod+f");
  for (let stop = 0; stop < 4; stop++) await app.keyboard.press("tab");
  await app.keyboard.press("right");
  await app.clock!.runFor(300);
  expect(state.groups[1]!.now).toBe("A / HK");
  await app.keyboard.press("enter");
  await app.waitUntil(() => state.groups[1]!.now === "A / JP");
});

test("draws every control", async () => {
  const app = await open("./src/Gallery.tsx", backend().options);
  await app.press("role:button[打开对话框…]");
  await app.waitFor("role:dialog[对话框]");
  await app.keyboard.press("escape");
  await app.waitUntil(() => app.layout("role:dialog[对话框]") === null);
});

test("has its commands and keys in the menu bar", async () => {
  const { options } = backend();
  let menus: Menu[] = [];
  const desktop = {
    ...options.modules["nsh/desktop"],
    "Menu.setApplicationMenu": (items: Menu[]) => {
      menus = items;
    },
  };
  const app = await open("./App.tsx", { ...options, modules: { ...options.modules, "nsh/desktop": desktop } });
  expect(menus.map((m) => m.label)).toEqual(["云帆", "编辑", "显示", "前往", "代理", "窗口", "帮助"]);
  // Command F is there while the page in sight has a search.
  const canFind = () => menus[1]!.submenu!.some((i) => i.label === "查找" && !i.disabled);
  expect(canFind()).toBe(false);
  await app.reopen();
  await app.press("id:page-rules");
  await app.waitUntil(canFind);
  await app.press("id:page-subscriptions");
  await app.waitUntil(() => !canFind());
});

test("offers at the second button what the menu of a row does", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-rules");
  await app.waitFor("text:cn");
  await app.rightClick("text:cn");
  await app.chooseMenuItem("移到分组 > Rest");
  await app.waitUntil(() => state.calls.includes("assign 1 Rest"));
});

test("names the node in use beside every page", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-settings");
  expect(app.texts()).toContain("软件直接上网，不经过节点");
  await app.press("id:toggle");
  // PROXY leads to NODE, and that to the node.
  await app.waitFor("text:HK");
  state.groups = state.groups.map((g) => (g.name === "NODE" ? { ...g, now: "A / JP" } : g));
  await app.waitFor("text:JP");
  state.mode = "direct";
  await app.waitFor("text:直连");
});

test("names the node of the way that most traffic takes", async () => {
  const { state, options } = backend();
  state.settings.systemProxy = true;
  state.groups.push({
    name: "Main",
    selectable: true,
    bySpeed: false,
    locked: false,
    takesNodes: true,
    now: "A / JP",
    members: [{ name: "A / JP" }],
  });
  // As after an import that took the rest along.
  state.mainWay = "Main";
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.waitFor("text:JP");
  await app.press("id:page-nodes");
  await app.press("id:group-Main");
  await app.waitFor("text:默认的线路：没有命中规则的流量都从这里走。");
  state.mode = "global";
  await app.waitFor("text:现在是「全局代理」，只有「Main」的选择起作用，其他策略组暂时不用。");
  state.mainWay = "DIRECT";
  await app.waitFor("text:没有使用节点，流量直接出去");
  expect(app.texts()).toContain("现在是「全局代理」，全部流量走直连，策略组暂时不用。");
  // With rules it is a choice to send only some through nodes.
  state.mode = "rule";
  await app.waitFor("text:只有规则指定的流量走节点");
  // A group that lost its nodes lets nothing out.
  state.mainWay = "Main";
  state.groups = state.groups.map((g) =>
    g.name === "Main" ? { ...g, now: "NO-NODE", members: [{ name: "NO-NODE" }] } : g,
  );
  await app.waitFor("text:策略组没有节点，连接会被拒绝");
  expect(app.texts()).not.toContain("NO-NODE");
  const line = { asked: 6, lost: 0, average: 18, jitter: 3 };
  state.check = { verdict: "good", local: line, node: null };
  await app.press("id:page-overview");
  await app.press("id:check-network");
  await app.waitFor("text:没有可用的节点");
});

test("keeps the menu of the tray up to date without a window", async () => {
  const { state, options } = backend();
  Object.assign(state.settings, { autoStart: true, systemProxy: true });
  let tray: { menu: Menu[] } = { menu: [] };
  const desktop = { ...options.modules["nsh/desktop"], "Tray.set": (t: typeof tray) => void (tray = t) };
  const app = await open("./App.tsx", { ...options, modules: { ...options.modules, "nsh/desktop": desktop } });
  await app.waitUntil(() => tray.menu[0]!.label === "运行中 · HK");
  // New delays alone do not make the menu again, which may be open.
  const before = tray;
  state.groups = state.groups.map((g) => ({ ...g, members: g.members.map((m) => ({ ...m, delay: 77 })) }));
  await app.clock!.runFor(11_000);
  expect(tray).toBe(before);
  // Of many nodes a menu holds some, and always the way without any.
  const nodes = Array.from({ length: 40 }, (_, i) => ({ name: `A / ${i}`, delay: 10 + i }));
  const members = [{ name: "NODE" }, { name: "DIRECT" }, ...nodes];
  state.groups = state.groups.map((g) => (g.name === "PROXY" ? { ...g, members } : g));
  await app.clock!.runFor(11_000);
  const all = (items: Menu[]): Menu[] => items.flatMap((i) => [i, ...all(i.submenu ?? [])]);
  const proxy = all(tray.menu)
    .find((i) => i.label === "PROXY")!
    .submenu!.map((i) => i.label);
  expect(proxy).toContain("直连");
  expect(proxy).toContain("其余 22 个在窗口中选择");
  // As when the network changes the mode.
  state.mode = "direct";
  await app.clock!.runFor(11_000);
  expect(tray.menu[0]!.label).toBe("运行中 · 全部直连 · 直连");
});

test("asks the kernel for less while nothing shows it", async () => {
  const { state, options } = backend();
  state.settings.autoStart = true;
  const app = await open("./App.tsx", options);
  await app.clock!.runFor(1000);
  const polled = async () => {
    state.polls = [];
    await app.clock!.runFor(10_000);
    return state.polls.filter((p) => p === "all").length;
  };
  expect(await polled()).toBe(2);
  // Whether it runs is looked at as often as ever.
  expect(state.polls.length).toBe(10);
  // On the first page the chart moves, and the clock of the test goes by its frames.
  await app.keyboard.press("mod+2");
  expect(await polled()).toBe(10);
});

test("shows the speed in the menu bar in few letters, while the kernel runs", async () => {
  const { state, options } = backend();
  const speed = { uploadRate: 0, downloadRate: 0 };
  const { poll } = state;
  state.poll = () => ({ ...poll()!, ...speed });
  let sets = 0;
  const desktop = { ...options.modules["nsh/desktop"], "Tray.set": () => void sets++ };
  state.settings.traySpeed = true;
  const app = await open("./App.tsx", {
    ...options,
    modules: { ...options.modules, "nsh/desktop": desktop },
  });
  await app.waitUntil(() => state.menuBar === "off");
  await app.reopen();
  await app.press("id:toggle");
  await app.waitUntil(() => state.menuBar === "on 0B 0B");
  await app.clock!.runFor(2000);
  const before = sets;
  for (const [up, down, text] of [
    [999, 1000, "999B 1.0K"],
    [44_954, 10_445, "44K 10K"],
    [1_022_900, 10_000_000, "999K 9.5M"],
    [1_023_600, 123_000_000, "1.0M 117M"],
  ] as const) {
    Object.assign(speed, { uploadRate: up, downloadRate: down });
    await app.waitUntil(() => state.menuBar === `on ${text}`);
  }
  // Setting the tray again would close a menu that is open.
  expect(sets).toBe(before);
  await app.press("id:page-settings");
  await app.press("id:settings-general");
  await app.press("id:tray-speed");
  await app.waitUntil(() => state.menuBar === "on");
  await app.press("id:toggle");
  await app.waitUntil(() => state.menuBar === "off");
});

test("tells whether the network or the node is slow", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.waitFor("text:HK");
  await app.press("id:check-network");
  await app.waitFor("text:节点不稳定");
  expect(state.calls).toContain("check A / HK");
  expect(app.texts()).toContain("波动 240 ms · 丢失 3/6");
  state.check = { verdict: "offline", local: { asked: 6, lost: 6, average: null, jitter: 0 }, node: null };
  await app.press("id:check-again");
  await app.waitFor("text:连不上网络");
  expect(app.texts()).toContain("没有响应");
  expect(app.layout("id:choose-node")).toBeNull();

  // A good network is not all there is to it.
  const again = async (title: string) => {
    await app.press("id:check-again");
    await app.waitFor(`text:${title}`);
  };
  const line = { asked: 6, lost: 0, average: 18, jitter: 3 };
  state.check = { verdict: "good", local: line, node: line };
  await again("没有接管流量");
  expect(app.layout("id:check-take")).not.toBeNull();
  state.check = { verdict: "good", local: line, node: null };
  await again("没有使用节点");
  expect(app.layout("id:choose-node")).not.toBeNull();
  await app.press("id:close-check");
  await app.press("id:side-system-proxy");
  await app.waitUntil(() => state.settings.systemProxy);
  state.check = { verdict: "good", local: line, node: line };
  await app.press("id:check-network");
  await app.waitFor("text:网络正常");
});

test("sends a program its own way and takes it back", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.press("id:page-rules");
  await app.press("id:show-programs");
  await app.waitUntil(() => app.texts().some((t) => /^最近 30 天有 \d+ 个$/.test(t)));
  await app.waitFor("text:app0");
  const send = async (way: string) => {
    await app.press("id:program-app0");
    await app.press(`role:option[${way}]`);
    await app.clock!.runFor(300);
  };
  await send("拦截");
  await app.waitUntil(() => state.rules[0]!.value === "app0");
  expect(state.rules[0]).toMatchObject({ target: "REJECT", simple: { kind: "process_name", value: "app0" } });
  await send("直连");
  await app.waitUntil(() => state.rules[0]!.target === "DIRECT");
  await send("按其他规则");
  await app.waitUntil(() => state.rules.every((r) => r.value !== "app0"));
  // Rules mean nothing in the other modes, and the page says so.
  state.mode = "global";
  await app.waitFor("text:现在是「全局代理」，规则暂时不生效。");
  state.groups = state.groups.map((g, i) => ({ ...g, locked: i === 0 }));
  await app.waitFor("text:现在是「全局代理」，只有走锁定的策略组的规则还生效。");
  await app.press("id:back-to-rules");
  await app.waitUntil(() => state.mode === "rule");
  await app.press("id:show-rules");
});

test("keeps where nodes come out as their subscription gets another name", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.press("id:page-nodes");
  await app.waitFor("id:nodes-more");
  await app.press("id:nodes-more");
  await app.press("role:menuitem[检测出口和服务]");
  const place = "text:🇯🇵 日本 东京 · 不支持 Claude";
  await app.waitFor(place);
  await app.press("id:page-subscriptions");
  await app.press("id:subscription-more-A");
  await app.press("role:menuitem[编辑…]");
  await app.clock!.runFor(300);
  await app.clear("id:edit-name");
  await app.type("id:edit-name", "机场");
  await app.press("id:save-edit");
  await app.waitUntil(() => app.layout("id:edit-name") === null);
  await app.press("id:page-nodes");
  await app.waitFor("id:member-机场 / HK");
  expect(app.layout(place)).not.toBeNull();

  // What another program finds is there with the page.
  state.exits = state.exits.map((e) => ({ ...e, refused: ["Netflix"] }));
  await app.press("id:page-rules");
  await app.press("id:page-nodes");
  await app.waitFor("text:🇯🇵 日本 东京 · 不支持 Netflix");
});

test("shows all that a backup or another program changed", async () => {
  const { state, options } = backend();
  state.settings.agent = "control";
  const app = await open("./src/Preview.tsx", options);
  app.onDialog(() => "恢复");
  const attention = () => app.accessibility("id:page-rules")!.description ?? "";
  const fail = (failures: number) => {
    state.ruleSets = state.ruleSets.map((s) => ({ ...s, failures }));
  };
  expect(attention()).toBe("");
  // The sidebar tells of the sets on every page, and not only once the user opens theirs.
  fail(3);
  await app.press("id:page-settings");
  await app.press("id:settings-tools");
  await app.press("id:restore");
  await app.press("role:menuitem[2026-01-02 03:04  2 条规则，1 个订阅]");
  await app.waitUntil(() => attention() !== "");
  fail(0);
  state.done = ["换了规则集的地址"];
  await app.clock!.runFor(1500);
  await app.waitUntil(() => attention() === "");
});

test("arranges the members of a group", () => {
  /** `A / 1` and so on with these delays, after a group and the direct way. */
  const group = (delays: (number | undefined)[], now: string): Group => ({
    name: "G",
    selectable: true,
    bySpeed: false,
    locked: false,
    takesNodes: true,
    now,
    members: [{ name: "AUTO" }, { name: "DIRECT" }, ...delays.map((delay, i) => ({ name: `A / ${i + 1}`, delay }))],
  });
  const wish = { fits: () => true, isSearch: false, showSilent: false, showAll: false };
  const names = (members: Member[]) => members.map((m) => m.name.replace("A / ", "")).join(" ");
  const look = (g: Group, order = orderOf(g, true, 0), more = {}) => {
    const { shown, all, silent } = arrange(g, order, { ...wish, ...more });
    return [names(shown), all.length, names(silent)];
  };
  // What is no node comes first, then the fastest. Those without an answer fold away, but for the one in use.
  const first = group([90, 0, undefined, 30, 0], "A / 5");
  expect(look(first)).toEqual(["AUTO DIRECT 4 1 5 3", 6, "2"]);
  expect(look(first, orderOf(first, false, 0))[0]).toBe("AUTO DIRECT 1 3 4 5");
  expect(look(first, undefined, { showSilent: true })).toEqual(["AUTO DIRECT 4 1 2 5 3", 7, "2"]);
  // A search finds them too, and tells of none.
  const fits = (m: Member) => /[24]$/.test(m.name);
  expect(look(first, undefined, { fits, isSearch: true })).toEqual(["4 2", 2, ""]);
  // Delays that change by themselves move nothing: one that falls silent stays, one that answers comes back.
  const order = orderOf(first, true, 0);
  const later = group([0, 20, undefined, 30, 0], "A / 5");
  expect(look(later, orderOf(later, true, 0, order))).toEqual(["AUTO DIRECT 4 1 2 5 3", 7, ""]);
  // A test the user sees sorts again.
  expect(look(later, orderOf(later, true, 1, order))).toEqual(["AUTO DIRECT 2 4 5 3", 6, "1"]);
  // When none answers it is the network, which says nothing of them.
  expect(look(group([0, 0], "AUTO"))).toEqual(["AUTO DIRECT 1 2", 4, ""]);
  // Of many only a few show, the one in use always among them.
  const many = group(
    Array.from({ length: 100 }, (_, i) => i + 1),
    "A / 90",
  );
  const { shown, all } = arrange(many, orderOf(many, true, 0), wish);
  expect([shown.length, shown.at(-1)!.name, all.length]).toEqual([60, "A / 90", 102]);
  expect(arrange(many, orderOf(many, true, 0), { ...wish, showAll: true }).shown.length).toBe(102);
});

test("finds what has all words and none of those with a minus", () => {
  expect(matches("Google Chrome Helper", "chrome goo")).toBe(true);
  expect(matches("Google Chrome Helper", "chrome -helper")).toBe(false);
  expect(matches("Google Chrome", " chrome  - -helper ")).toBe(true);
  expect(matches("anything", " ")).toBe(true);
});

test("finds where nodes come out and what works there", async () => {
  const { state, options } = backend();
  // What takes no traffic is told in the place of where that comes out.
  state.settings.systemProxy = true;
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.press("id:page-nodes");
  await app.waitFor("id:nodes-more");
  await app.press("id:nodes-more");
  await app.press("role:menuitem[检测出口和服务]");
  await app.waitFor("text:🇯🇵 日本 东京 · 不支持 Claude");
  // A service finds the nodes it works through.
  await app.type("id:search", "netflix");
  await app.waitUntil(() => app.layout("id:member-A / JP") === null);
  expect(app.texts()).toContain("NODE");
  await app.clear("id:search");

  // The sidebar says where the traffic comes out.
  expect(app.texts()).toContain("🇯🇵 日本 东京");
  expect(app.layout("id:place-all")).toBeNull();
  // A group can hold the nodes of a place.
  await app.press("id:nodes-more");
  await app.press("role:menuitem[新建策略组…]");
  await app.type("id:policy-name", "日本");
  await app.press("id:country-JP");
  await app.waitFor("text:现在有 1 个节点：A / HK");
  await app.press("id:save-policy");
  await app.waitUntil(() => state.policies.at(-1)!.name === "日本");
  expect(state.policies.at(-1)!.nodes!.countries).toEqual(["JP"]);
  expect(state.policies.at(-1)!.nodes!.services).toEqual([]);
});

test("shows the nodes of one place", async () => {
  const { state, options } = backend();
  const exit = { ip: "203.0.113.7", city: "", works: [], refused: [], unknown: [], at: 0 };
  state.exits = [
    { ...exit, node: "A / HK", country: "HK" },
    { ...exit, node: "A / JP", country: "JP" },
  ];
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.press("id:page-nodes");
  await app.waitFor("text:🇭🇰 香港");
  await app.press("id:place-JP");
  await app.waitUntil(() => app.layout("id:member-A / HK") === null);
  expect(app.layout("id:member-A / JP")).not.toBeNull();
  await app.type("id:search", "hk");
  await app.waitFor("text:没有符合「hk」的节点");
  // Clearing goes back to all, not to half of them.
  await app.press("id:clear-search");
  await app.waitFor("id:member-A / HK");
  await app.waitFor("id:member-A / JP");
});

test("puts nodes under their subscriptions, and says once what those have in common", async () => {
  const { state, options } = backend();
  const members = ["A / a1", "B / b1", "A / a2", "B / b2"].map((name) => ({ name }));
  state.groups = state.groups.map((g) => (g.name === "NODE" ? { ...g, now: "A / a1", members } : g));
  const exit = { ip: "203.0.113.7", city: "", works: [], refused: [], unknown: [], at: 0 };
  const country = (name: string) => (name === "B / b2" ? "HK" : "JP");
  state.exits = members.map(({ name }) => ({ ...exit, node: name, country: country(name) }));
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.press("id:page-nodes");
  await app.waitFor("id:member-B / b2");
  // The mock gives 0, 100, 200 and 300 ms: the subscription of the fastest comes first.
  await app.press("id:test-NODE");
  const names = () => app.texts().filter((t) => /^([ab]\d|[AB]|2 个)$/.test(t));
  await app.waitUntil(() => names().slice(-8).join() === "B,2 个,b1,b2,A,2 个,a2,a1");
  const inside = (id: string) => app.texts(`id:member-${id}`).join();
  expect(inside("A / a2")).toBe("a2200 ms");
  expect(inside("B / b1")).toBe("b1100 ms🇯🇵 日本");
  expect(inside("B / b2")).toBe("b2300 ms🇭🇰 香港");
  // The keys go from card to card, past the titles, so for the screen reader each says it too.
  expect(app.accessibility("id:member-A / a2")!.description).toBe("A，🇯🇵 日本");
  expect(app.accessibility("id:member-B / b1")!.description).toBe("B");
  // What a filter leaves can have more in common.
  await app.press("id:place-JP");
  await app.waitUntil(() => app.layout("id:member-B / b2") === null);
  expect(inside("B / b1")).toBe("b1100 ms");
});

test("keeps the subscriptions in their places when a node far down is in use", async () => {
  const { state, options } = backend();
  const members = ["A", "B"].flatMap((s) => Array.from({ length: 40 }, (_, i) => ({ name: `${s} / ${s}${i}` })));
  state.groups = state.groups.map((g) => (g.name === "NODE" ? { ...g, now: "B / B39", members } : g));
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.press("id:page-nodes");
  await app.waitFor("id:member-B / B39");
  const titles = () => app.texts().filter((t) => /^[AB]$/.test(t));
  expect(titles().slice(-2)).toEqual(["A", "B"]);
  const place = app.layout("id:member-A / A3")!.y;
  await app.press("id:member-A / A3");
  await app.waitUntil(() => state.groups[1]!.now === "A / A3");
  await app.clock!.runFor(1000);
  expect(app.layout("id:member-A / A3")!.y).toBe(place);
});

test("shows a flag once, and a city without a Chinese name as it is", async () => {
  const { state, options } = backend();
  const flagged = "A / 🇯🇵 JP";
  state.groups = state.groups.map((g) => ({
    ...g,
    members: g.members.map((m) => (m.name === "A / JP" ? { ...m, name: flagged } : m)),
  }));
  const exit = { ip: "203.0.113.7", works: [], refused: [], unknown: [], at: 0 };
  state.exits = [
    { ...exit, node: "A / HK", country: "JP", city: "Nagano" },
    { ...exit, node: flagged, country: "JP", city: "Osaka" },
    // The system does not draw this one everywhere.
    { ...exit, node: "A / other", country: "TW", city: "Taipei" },
  ];
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.press("id:page-nodes");
  await app.waitFor("text:🇯🇵 日本 Nagano");
  await app.waitFor("text:日本 大阪");
  await app.waitFor("text:台湾");
});

test("claims no more of a service than its answer", async () => {
  const { state, options } = backend();
  const exit = { ip: "203.0.113.7", country: "JP", city: "Tokyo", at: 1, refused: [] };
  state.exits = [
    { node: "A / HK", works: ["Netflix"], unknown: ["ChatGPT", "Claude"], ...exit },
    { node: "A / JP", works: ["Netflix", "Claude"], unknown: [], ...exit },
  ];
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.press("id:page-nodes");
  await app.waitFor("text:🇯🇵 日本 东京 · 支持 Netflix");
  expect(app.texts()).toContain("🇯🇵 日本 东京 · 服务都支持");
});

test("says that rules about programs do nothing without the permission", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  const notice = "内核没有 root 权限，看不到连接属于哪个软件，按软件的规则不会生效。";
  await app.press("id:page-rules");
  await app.press("id:open-add");
  expect(app.texts()).not.toContain(notice);
  await app.press("id:rule-kind");
  await app.press("role:option[软件]");
  await app.waitFor(`text:${notice}`);
  await app.press("id:see-rights");
  await app.press("id:authorize");
  await app.waitUntil(() => state.settings.authorized);
  await app.press("id:page-rules");
  await app.waitUntil(() => !app.texts().includes(notice));
});

test("counts all rules of a group that is removed, and never the last one", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  const asked: string[] = [];
  app.onDialog((dialog) => {
    asked.push(dialog.title ?? "");
    return "取消";
  });
  state.rules = state.rules.map((r) => ({ ...r, group: "Own" }));
  await app.press("id:page-rules");
  await app.waitFor("text:2 条 · 全部直连");
  // The last rule is in no group, so it stays when they are folded.
  await app.press("id:rules-Own");
  await app.waitUntil(() => !app.texts().includes("a.example"));
  expect(app.texts()).toContain("以上都没有命中的流量");
  await app.type("id:search", "a.example");
  await app.press("id:group-more-Own");
  await app.press("role:menuitem[删除分组和规则…]");
  await app.waitUntil(() => asked.length === 1);
  expect(asked[0]).toBe("删除分组「Own」和其中的 2 条规则？");
});

test("lets other programs ask only when the user allows it", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-settings");
  await app.press("id:settings-tools");
  expect(app.layout("id:install-command")).toBeNull();
  await app.press("id:agent");
  await app.press("role:option[可以查看和切换]");
  await app.waitUntil(() => state.settings.agent === "control");
  await app.press("id:install-command");
  await app.waitFor("text:已安装到 /home/me/.local/bin/yunfan。在终端输入 yunfan help 查看用法。");
  state.done = ["NODE 切换到 A / JP", "模式改为 rule"];
  await app.clock!.runFor(1500);
  await app.waitUntil(() => app.texts().some((t) => t.includes("NODE 切换到 A / JP")));
  expect(app.texts().some((t) => t.includes("模式改为 rule"))).toBe(true);
  await app.press("id:agent-usage");
  await app.waitUntil(() => state.settings.agentUsage);
});

test("lets the user decide on the changes an AI tool wants", async () => {
  const { state, options } = backend();
  state.settings.agent = "control";
  const app = await open("./src/Preview.tsx", options);
  const wants = (id: number) => {
    state.proposal = {
      id,
      reason: "少一条",
      changes: ["删除「域名 a.example」（走「直连」）"],
      closesConnections: id > 1,
    };
  };
  wants(1);
  await app.clock!.runFor(1500);
  await app.waitFor("text:1. 删除「域名 a.example」（走「直连」）");
  expect(app.texts()).toContain("它写的理由：少一条");
  // Closing it is no yes.
  await app.keyboard.press("escape");
  await app.waitUntil(() => state.calls.includes("decline 1"));
  await app.waitUntil(() => app.layout("id:apply-changes") === null);

  wants(2);
  await app.clock!.runFor(1500);
  await app.waitFor("id:apply-changes");
  expect(app.texts().some((t) => t.includes("现有连接会断开一次"))).toBe(true);
  await app.press("id:apply-changes");
  await app.waitUntil(() => state.calls.includes("apply 2"));
  await app.press("id:undo-change");
  await app.waitUntil(() => state.calls.includes("undo changes"));

  // Another that comes meanwhile does not take the place of the one that is read.
  wants(5);
  await app.clock!.runFor(1500);
  await app.waitFor("id:apply-changes");
  wants(6);
  await app.clock!.runFor(3000);
  await app.press("id:apply-changes");
  await app.waitUntil(() => state.calls.includes("apply 5"));

  // One that fits no more says so, and can only be closed.
  state.denied = true;
  wants(3);
  await app.clock!.runFor(1500);
  await app.press("id:apply-changes");
  await app.waitFor("text:规则已经变化，请重新读取规则");
  expect(app.layout("id:apply-changes")).toBeNull();
  // It waits no more, and still can be read.
  state.proposal = null;
  await app.clock!.runFor(3000);
  expect(app.texts()).toContain("规则已经变化，请重新读取规则");
  await app.press("id:decline-changes");
  await app.waitUntil(() => app.layout("id:decline-changes") === null);
});

test("says on the first page which way the traffic takes", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.waitFor("text:未运行");
  const says = () => app.texts("id:headline").join();
  const shows = (text: string) => app.waitUntil(() => app.texts().some((t) => t.includes(text)));
  expect(says()).toBe("未运行");
  await app.press("id:start");
  await app.waitFor("text:没有接管流量，仅代理端口可用");
  expect(says()).toBe("运行中");
  await app.press("id:side-system-proxy");
  await app.waitUntil(() => says() === "流量经过 HK");
  // Nobody looked yet where the node comes out, and that only happens when it is asked for.
  await app.press("id:check-exits");
  await shows("203.0.113.7");
  await app.waitFor("text:Netflix");
  expect(app.layout("id:check-exits")).toBeNull();
  await app.press("id:mode-direct");
  await app.waitUntil(() => state.mode === "direct");
  state.mainWay = "DIRECT";
  await app.waitFor("text:全部流量直接出去，不经过节点。");
  // Those on the default route are named too, as there is room for a name.
  state.groups = [
    ...state.groups,
    ...["甲", "乙", "丙", "丁"].map((name) => ({
      ...state.groups[0]!,
      name,
      now: "PROXY",
      members: [{ name: "PROXY" }],
    })),
  ];
  await app.waitFor("id:see-group-丁");
  // From each card to what it is about.
  await app.press("id:see-group-PROXY");
  await app.waitFor("id:member-NODE");
  await app.press("id:page-overview");
  await app.press("id:way-rules");
  await app.waitFor("text:a.example");
});

test("never says on the first page that there are no connections while there are", async () => {
  const { options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.waitFor("text:1 个连接");
  await app.press("id:feed-week");
  expect(app.texts()).toContain("1 个连接");
  await app.press("id:page-settings");
  await app.clock!.runFor(3000);
  await app.press("id:page-overview");
  expect(app.texts()).toContain("1 个连接");
  // Nor does it as it comes back in sight.
  await app.setLifecycle("background");
  await app.clock!.runFor(20_000);
  await app.setLifecycle("active");
  expect(app.texts()).toContain("1 个连接");
});

test("does no more than without a window while nobody can see it", async () => {
  const { state, options } = backend();
  const native = options.modules["app-native"] as unknown as Record<string, (...a: unknown[]) => unknown>;
  const asked: string[] = [];
  for (const name of ["Traffic.summary", "Kernel.memory", "Kernel.groups"]) {
    const answer = native[name]!;
    native[name] = (...a) => {
      asked.push(name);
      return answer(...a);
    };
  }
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.waitFor("text:1 个连接");
  await app.setLifecycle("background");
  await app.clock!.runFor(2000);
  const polls = state.polls.length;
  asked.length = 0;
  await app.clock!.runFor(30_000);
  const since = state.polls.slice(polls);
  // Whether the kernel runs is asked for all the same.
  expect(since.length).toBeGreaterThan(25);
  expect(since.filter((p) => p === "all").length).toBeLessThan(8);
  expect(asked.filter((a) => a !== "Kernel.groups")).toEqual([]);
  expect(asked.length).toBeLessThan(5);
  await app.setLifecycle("active");
  expect(asked).toContain("Traffic.summary");
});

test("shows a way as it is: refused, without rules, and with a node that did not answer", async () => {
  const { state, options } = backend();
  state.settings.systemProxy = true;
  (options.modules["app-native"] as Native)["Exits.check"] = () => {
    const none = { ip: "", country: "", city: "", works: [], refused: [], unknown: ["Netflix"], at: 1 };
    state.exits = [{ node: "A / HK", ...none }];
  };
  const app = await open("./src/Preview.tsx", options);
  const way = () => app.texts("id:way").join("|");
  await app.press("id:toggle");
  await app.waitUntil(() => /条规则/.test(way()) && way().includes("还没有检测"));
  await app.press("id:check-exits");
  await app.waitUntil(() => way().includes("检测时没有响应"));
  await app.press("id:mode-global");
  await app.waitUntil(() => way().includes("全局代理") && !/条规则/.test(way()));
  // A group that is left without nodes.
  state.groups = state.groups.map((g) => ({ ...g, now: "NO-NODE", members: [{ name: "NO-NODE" }] }));
  await app.waitUntil(() => way().endsWith("出口–"));
  expect(way()).not.toContain("本地网络");
});

test("says where it was asked for that something failed", async () => {
  const { state, options } = backend();
  const native = options.modules["app-native"] as Native;
  native["Subscriptions.update"] = (id: string) => {
    state.subscriptions.find((s) => s.id === id)!.error = "下载失败";
    throw new Error("下载失败");
  };
  native["Subscriptions.hideNodes"] = () => {
    throw new Error("磁盘已满");
  };
  native["Backups.exportTo"] = () => {
    throw new Error("没有写入权限");
  };
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.press("id:update-shown");
  await app.waitFor("text:下载失败");
  await app.press("id:page-nodes");
  await app.rightClick("id:member-A / HK");
  await app.chooseMenuItem("隐藏这个节点");
  await app.waitFor("text:磁盘已满");
  state.denied = false;
  await app.press("id:page-settings");
  await app.press("id:settings-tools");
  await app.press("id:export");
  await app.press("id:save-backup");
  await app.waitFor("text:没有写入权限");
  expect(app.layout("id:backup-password")).toBeNull();
});

test("divides the traffic of today by where it went, and leaves nothing out", async () => {
  const { state, options } = backend();
  const share = (name: string, download: number) => ({ name, upload: 0, download });
  const all = { upload: 0, programs: [], days: [] };
  state.traffic = () => ({ ...all, download: 4000, nodes: [share("A / HK", 2000), share("DIRECT", 1000)] });
  const app = await open("./src/Preview.tsx", options);
  await app.waitFor("text:经过节点");
  const texts = app.texts();
  const after = (name: string) => texts.slice(texts.indexOf(name) + 1).slice(0, 2);
  expect(after("经过节点")).toEqual(["2.0 KB", "50%"]);
  expect(after("短连接")).toEqual(["1.0 KB", "25%"]);
  // A day without any says so, in the lists too.
  state.traffic = () => ({ ...all, download: 0, nodes: [] });
  await app.clock!.runFor(5000);
  await app.press("id:feed-programs");
  await app.waitUntil(() => app.texts().filter((t) => t === "今天还没有流量").length === 2);
  await app.press("id:feed-week");
  await app.waitFor("text:这段时间还没有流量，统计在云帆运行时进行。");
  await app.press("id:feed-connections");
});

test("draws the speeds as a wave that keeps its shape as it goes by", () => {
  const speeds = Array.from({ length: 61 }, (_, i) => (i % 9 ? 2_000 : 900_000));
  const [before, after] = [wave(speeds.slice(0, 60), 60), wave(speeds.slice(1), 60)];
  // It went on by one second, which is a few points.
  const step = (before.length - 1) / drawn(60);
  after.slice(0, -step).forEach((point, i) => expect(point.front).toBeCloseTo(before[i + step]!.front, 6));
  // Without any the water is still, and never below the ground.
  expect(new Set(wave([], 60).map((p) => p.front)).size).toBe(1);
  expect(Math.min(...before.map((p) => p.back))).toBeGreaterThan(0);
});

test("lists all at once on the first page of a high window", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", { ...options, width: 1400, height: 1400 });
  await app.waitFor("text:今天的软件");
  expect(app.layout("id:feed-programs")).toBeNull();
  expect(app.texts()).toContain("最近 7 天");
  await app.press("id:toggle");
  // The connections are asked for, though no list of them was chosen.
  await app.waitFor("text:a.example:443");
  // There is room for more of them, and only so many are drawn.
  const many = Array.from({ length: 60 }, (_, i) => ({ ...connection, id: `m${i}`, host: `m${i}.example:443` }));
  state.poll = () => ({ upload: 0, download: 0, uploadRate: 0, downloadRate: 0, connections: many });
  const hosts = () => app.texts().filter((t) => /^m\d+\.example:443$/.test(t)).length;
  await app.waitUntil(() => hosts() > 7);
  expect(hosts()).toBeLessThan(30);
});

test("leads from the first page to what needs the user", async () => {
  const { state, options } = backend();
  state.subscriptions = state.subscriptions.map((s) => ({ ...s, failures: 3 }));
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:see-subscriptions");
  await app.waitFor("id:update-A");
});

test("lists on the first page what moved the most, and how much of the subscription is left", async () => {
  const { state, options } = backend();
  const more = { ...connection, id: "c2", host: "b.example:443", downloadTotal: 9_000_000 };
  state.poll = () => ({ upload: 0, download: 0, uploadRate: 0, downloadRate: 0, connections: [connection, more] });
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.waitFor("text:2 个连接");
  const hosts = () => app.texts().filter((t) => /^[ab]\.example:443$/.test(t));
  expect(hosts()).toEqual(["b.example:443", "a.example:443"]);
  expect(app.texts()).toContain("剩余，共 2.0 KB");
  await app.press("id:see-all-subscriptions");
  await app.waitFor("id:update-A");
});

test("joins the Tailscale network with a switch, and says what it waits for", async () => {
  const { state, options } = backend();
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-settings");
  await app.press("id:settings-tailscale");
  await app.waitFor("id:tailscale");
  // Off as the app comes, with nothing else to set.
  expect(app.layout("id:tailscale-routes")).toBeNull();
  await app.press("id:tailscale");
  await app.waitFor("id:tailscale-login");
  expect(state.settings.tailscale).toBe(true);
  await app.press("id:tailscale-routes");
  await app.waitUntil(() => state.settings.tailscaleRoutes);
  // Nothing is open to its devices until the user says so, and never the app's own proxy.
  await app.press("id:edit-tailscale-ports");
  await app.type("id:tailscale-ports", "7890");
  await app.press("id:save-tailscale-ports");
  await app.waitFor("text:不能开放云帆自己的端口：7890");
  await app.clear("id:tailscale-ports");
  await app.type("id:tailscale-ports", "5900, 21118");
  await app.press("id:save-tailscale-ports");
  await app.waitUntil(() => app.layout("id:tailscale-ports") === null);
  expect(state.settings.tailscalePorts).toEqual([5900, 21118]);
  // A service by its name goes into the field, and is open once the user saves it.
  // What runs here comes first, once it was looked for.
  await app.clock!.runFor(3000);
  await app.press("id:offered-ports");
  await app.press("role:menuitem[6767（Paseo）]");
  await app.waitUntil(() => app.value("id:tailscale-ports") === "5900, 21118, 6767");
  await app.press("id:offered-ports");
  await app.press("role:menuitem[远程控制和文件]");
  await app.press("role:menuitem[22（SSH）]");
  await app.waitUntil(() => app.value("id:tailscale-ports") === "5900, 21118, 6767, 22");
  expect(state.settings.tailscalePorts).toEqual([5900, 21118]);
  await app.press("id:save-tailscale-ports");
  await app.waitUntil(() => app.layout("id:tailscale-ports") === null);
  expect(state.settings.tailscalePorts).toEqual([5900, 21118, 6767, 22]);
  // A server of the user's own. What is wrong with it is told at the field, which stays.
  await app.press("id:edit-tailscale-server");
  await app.type("id:tailscale-server", "hs.example");
  await app.press("id:save-tailscale-server");
  await app.waitFor("text:请填写 https:// 开头的网址");
  await app.clear("id:tailscale-server");
  await app.type("id:tailscale-server", "https://hs.example");
  await app.press("id:save-tailscale-server");
  await app.waitUntil(() => app.layout("id:tailscale-server") === null);
  expect(state.settings.tailscaleServer).toBe("https://hs.example");
  // The login was in the browser.
  state.tailnet = { state: "on", login: "", network: "home.example", entered: " home.example" };
  await app.clock!.runFor(3000);
  await app.waitFor("id:tailscale-logout");
  expect(app.texts().some((s) => s.includes("已连接 home.example") && s.includes("走代理的软件"))).toBe(true);
  app.onDialog(() => "退出登录");
  await app.press("id:tailscale-logout");
  await app.waitUntil(() => !state.settings.tailscale);
  expect(state.calls).toContain("log out");
  await app.waitUntil(() => app.layout("id:tailscale-routes") === null);
});

test("shows what is open again after another login to the same Tailscale network", async () => {
  const { state, options } = backend();
  const told: { title: string; body?: string }[] = [];
  const nsh = { "Notifications.show": (n: (typeof told)[number]) => void told.push(n) };
  Object.assign(state.settings, { tailscale: true, tailscalePorts: [5900], tailscaleExit: true });
  state.tailnet = { state: "on", login: "", network: "home.example", entered: " home.example" };
  const app = await open("./src/Preview.tsx", { ...options, modules: { ...options.modules, nsh } });
  await app.press("id:toggle");
  await app.press("id:page-settings");
  await app.press("id:settings-tailscale");
  await app.waitFor("text:/5900/");
  app.onDialog(() => "退出登录");
  await app.press("id:tailscale-logout");
  await app.waitUntil(() => !state.settings.tailscale);
  await app.press("id:tailscale");
  await app.waitUntil(() => state.settings.tailscale && !app.texts().some((s) => s.includes("5900")));
  // Rust gives back what was open a moment after the login, which was in the browser.
  state.tailnet = { state: "on", login: "", network: "home.example", entered: "" };
  await app.clock!.runFor(3000);
  Object.assign(state.settings, state.putAway);
  state.tailnet = { ...state.tailnet, entered: " home.example" };
  await app.clock!.runFor(3000);
  await app.waitFor("text:/5900/");
  // The same for whoever is told of a new device, with no window that looks.
  await app.press("id:page-nodes");
  state.settings = { ...state.settings, tailscalePorts: [22], tailscaleExit: false };
  state.arrived.push("phone");
  await app.clock!.runFor(5000);
  await app.waitUntil(() => told.some((n) => JSON.stringify(n).includes("22")));
});

test("tells that the Tailscale network wants another login", async () => {
  const { state, options } = backend();
  const told: string[] = [];
  const nsh = { "Notifications.show": (n: { title: string }) => void told.push(n.title) };
  state.settings.tailscale = true;
  const app = await open("./src/Preview.tsx", { ...options, modules: { ...options.modules, nsh } });
  await app.clock!.runFor(2 * 60_000 + 1000);
  await app.waitUntil(() => told.includes("Tailscale 需要登录"));
});

test("asks whether a device in the Tailscale network may connect to a port", async () => {
  const { state, options } = backend();
  const told: { id: string; title: string; actions?: { id: string }[] }[] = [];
  const nsh = { "Notifications.show": (n: (typeof told)[number]) => void told.push(n) };
  Object.assign(state.settings, { tailscale: true, autoStart: true });
  state.tailnet = { state: "on", login: "", network: "home.example", entered: " home.example" };
  const app = await open("./src/Preview.tsx", { ...options, modules: { ...options.modules, nsh } });
  const ask = (port: number) => ({ port, udp: port === 5901, device: "phone", from: "100.64.0.3", at: Date.now() });
  state.askedPorts = [ask(5901), ask(5900)];
  await app.clock!.runFor(5000);
  await app.waitUntil(() => told.length === 2);
  expect(told[0]!.title).toBe("「phone」想连接端口 UDP 5901（屏幕共享的高性能模式）");
  expect(told[0]!.actions!.map((a) => a.id)).toEqual(["allow", "ignore"]);
  // The same again is no news.
  await app.clock!.runFor(20_000);
  expect(told.length).toBe(2);
  await app.press("id:page-settings");
  await app.press("id:settings-tailscale");
  await app.press("id:allow-port-5900");
  await app.waitUntil(() => state.settings.tailscalePorts.includes(5900) && app.layout("id:allow-port-5900") === null);
  await app.press("id:ignore-port-5901");
  await app.waitUntil(() => app.layout("id:allow-port-5901") === null);
  expect(state.calls).toContain("ignore 5901");
  expect(state.settings.tailscalePorts).toEqual([5900]);
  // That was for the one that asked. Another asks for the same port anew.
  expect(app.texts()).toContain("phone");
  state.askedPorts = [{ ...ask(5900), device: "nas", from: "fd7a:115c:a1e0::2" }];
  await app.clock!.runFor(5000);
  await app.waitUntil(() => told.length === 3);
  expect(told[2]!.id).toBe("tailscale-port:5900:fd7a:115c:a1e0::2");
  await app.press("id:allow-port-5900");
  await app.waitUntil(() => app.texts().includes("2 个设备") && app.texts().some((s) => s.startsWith("phone、nas · ")));
  // Whoever connects from afar cannot wake this Mac.
  await app.press("id:tailscale-awake");
  await app.waitUntil(() => !state.settings.tailscaleAwake);
  // Another port of a service that is there is not idle, though nobody listens at it yet.
  state.settings.tailscalePorts = [5900, 5901, 6767, 21119];
  await app.press("id:tailscale-routes");
  await app.waitFor("text:21119（RustDesk）");
  expect(app.texts()).toContain("6767（Paseo）");
  await app.waitFor("text:现在没有软件在用");
  expect(app.texts().filter((s) => s === "现在没有软件在用").length).toBe(1);
  // Who opened more ports for the faster mode learns that it is of no use.
  expect(app.texts().filter((s) => s.startsWith("经 Tailscale 用不了高性能模式")).length).toBe(1);
  expect(app.texts().filter((s) => s.includes("请用普通模式")).length).toBe(1);
  // Some program that tries them all is told of once.
  state.askedPorts = [1, 2, 3, 4].map(ask);
  await app.clock!.runFor(5000);
  await app.waitUntil(() => told.length === 4);
  expect(told[3]!.title).toBe("Tailscale 里有设备想连接 4 个端口");
  expect(told[3]!.actions).toBeUndefined();
});

test("opens a port to chosen devices of the Tailscale network", async () => {
  const { state, options } = backend();
  Object.assign(state.settings, { tailscale: true, tailscalePorts: [5900] });
  state.tailnet = { state: "on", login: "", network: "home.example", entered: " home.example" };
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-settings");
  await app.press("id:settings-tailscale");
  const choose = async (label: string) => {
    // The control says it too, when it is the choice now.
    const isNow = app.texts().includes(label);
    await app.press("id:port-devices-5900");
    await app.press(isNow ? `text:${label} >> nth=1` : `text:${label}`);
    // The menu closes.
    await app.clock!.runFor(500);
  };
  const chosen = () => state.settings.tailscaleOnly.map((p) => p.devices.map((d) => d.title));
  await app.waitFor("text:所有设备");
  await choose("nas");
  await app.waitUntil(() => app.texts().includes("nas"));
  await choose("phone");
  const hasBoth = () => app.texts().some((s) => s.startsWith("nas、phone · "));
  await app.waitUntil(hasBoth);
  expect(chosen()).toEqual([["nas", "phone"]]);
  // The last one taken away leaves none, and not all.
  Object.assign(state.settings, {
    tailscaleOnly: [{ port: 5900, devices: [{ title: "nas", address: "100.64.0.2" }] }],
  });
  await app.press("id:tailscale-routes");
  await app.waitUntil(() => !hasBoth());
  await choose("nas");
  await app.waitFor("text:没有设备");
  expect(chosen()).toEqual([[]]);
  await choose("所有设备");
  await app.waitUntil(() => state.settings.tailscaleOnly.length === 0);
});

test("shares the network at home and the way to the internet with the Tailscale network", async () => {
  const { state, options } = backend();
  Object.assign(state.settings, { tailscale: true });
  state.tailnet = { state: "on", login: "", network: "home.example", entered: " home.example" };
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-settings");
  await app.press("id:settings-tailscale");
  await app.waitFor("id:edit-tailscale-networks");
  expect(app.layout("id:tailscale-awake")).toBeNull();
  // The one this Mac is in is there to be saved, and nothing is shared before that.
  await app.press("id:edit-tailscale-networks");
  expect(state.settings.tailscaleNetworks).toEqual([]);
  await app.waitFor("id:save-tailscale-networks");
  await app.press("id:save-tailscale-networks");
  await app.waitUntil(() => state.settings.tailscaleNetworks[0] === "192.168.1.0/24");
  await app.waitFor("id:tailscale-awake");
  await app.waitUntil(() => app.texts().some((s) => s.includes("访问 192.168.1.0/24 里的所有设备")));
  await app.press("id:tailscale-exit");
  await app.waitUntil(() => app.texts().some((s) => s.startsWith("还没有批准")));
  state.tailnetDevices[0]!.exit = true;
  await app.clock!.runFor(3000);
  await app.waitUntil(() => app.texts().some((s) => s.startsWith("在手机的 Tailscale App 里选这台电脑")));
});

test("tells a week before the login to the Tailscale network ends", async () => {
  for (const [days, titles] of [
    [8, []],
    [6, ["Tailscale 的登录快到期了"]],
  ] as const) {
    const { state, options } = backend();
    const told: string[] = [];
    const nsh = { "Notifications.show": (n: { title: string }) => void told.push(n.title) };
    state.settings.tailscale = true;
    state.tailnet = { state: "on", login: "", network: "home.example", entered: " home.example" };
    state.tailnetDevices[0]!.expires = new Date(Date.now() + days * 24 * 60 * 60_000).toISOString();
    // One that waits for an answer is told of by itself, and hides nothing.
    state.askedPorts = [{ port: 22, udp: false, device: "phone", from: "100.64.0.3", at: Date.now() }];
    const app = await open("./src/Preview.tsx", { ...options, modules: { ...options.modules, nsh } });
    await app.clock!.runFor(2 * 60_000 + 1000);
    expect(told.filter((title) => !title.includes("想连接端口"))).toEqual([...titles]);
  }
});

test("tells of a new device in the Tailscale network, and of what it can use", async () => {
  const { state, options } = backend();
  const told: { id: string; title: string; body: string }[] = [];
  const nsh = { "Notifications.show": (n: (typeof told)[number]) => void told.push(n) };
  Object.assign(state.settings, { tailscale: true, autoStart: true, tailscalePorts: [22, 5900] });
  state.settings.tailscaleOnly = [{ port: 22, devices: [] }];
  state.tailnet = { state: "on", login: "", network: "home.example", entered: " home.example" };
  const app = await open("./src/Preview.tsx", { ...options, modules: { ...options.modules, nsh } });
  await app.clock!.runFor(5000);
  expect(told).toEqual([]);
  state.arrived = ["tablet", "tv"];
  await app.clock!.runFor(10_000);
  await app.waitUntil(() => told.length === 1);
  expect(told[0]!.title).toBe("Tailscale 网络里有新设备：tablet、tv");
  // Not the port that is for chosen devices.
  expect(JSON.stringify(told[0])).toContain("端口 5900（屏幕共享）。");
});

test("tells of files that devices of the Tailscale network sent", async () => {
  const { state, options } = backend();
  const told: { id: string; title: string; body: string }[] = [];
  const nsh = { "Notifications.show": (n: (typeof told)[number]) => void told.push(n) };
  Object.assign(state.settings, { tailscale: true, autoStart: true });
  state.tailnet = { state: "on", login: "", network: "home.example", entered: " home.example" };
  const app = await open("./src/Preview.tsx", { ...options, modules: { ...options.modules, nsh } });
  const file = (name: string, from = "phone", problem = "") => ({ name, from, problem });
  const next = async (...files: ReturnType<typeof file>[]) => {
    told.length = 0;
    state.received = files;
    await app.clock!.runFor(5000);
    await app.waitUntil(() => told.length > 0);
    return told.map((n) => `${n.id} ${n.title} ${n.body}`);
  };
  expect(await next(file("a.jpg"))).toEqual(["tailnet-files 收到 a.jpg 来自 phone，已存到“下载”。"]);
  // The sender of one from before the kernel started is not known.
  expect(await next(file("a.jpg", ""))).toEqual(["tailnet-files 收到 a.jpg 已存到“下载”。"]);
  expect(await next(file("a.jpg"), file("b.jpg"), file("c.mov", "phone", "磁盘已满"))).toEqual([
    "tailnet-files 收到 2 个文件 来自 phone，已存到“下载”。",
    "tailscale-files 没能把 c.mov 存到“下载” 磁盘已满",
  ]);
  await app.press("id:page-settings");
  await app.press("id:settings-tailscale");
  await app.press("id:tailscale-files");
  await app.waitUntil(() => state.calls.includes("show files"));
});

test("sends a device of the Tailscale network one way, once it goes through this Mac", async () => {
  const { state, options } = backend();
  Object.assign(state.settings, { tailscale: true, autoStart: true });
  state.tailnet = { state: "on", login: "", network: "home.example", entered: " home.example" };
  Object.assign(state.tailnetDevices[2]!, { todayReceived: 3_000_000, todaySent: 1000 });
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-connections");
  await app.press("id:show-tailnet");
  await app.waitUntil(() => app.texts().some((s) => s.startsWith("上次 2026-01-02") && s.includes("，今天 ")));
  expect(app.layout("id:tailnet-target-phone")).toBeNull();
  await app.press("id:open-tailscale");
  await app.press("id:tailscale-exit");
  await app.waitUntil(() => state.settings.tailscaleExit);
  await app.press("id:page-connections");
  await app.waitFor("id:tailnet-target-phone");
  // This Mac goes by the rules like all else on it.
  expect(app.layout("id:tailnet-target-mac")).toBeNull();
  await app.press("id:tailnet-target-phone");
  await app.press("text:拦截");
  await app.waitUntil(() => state.tailnetDevices[2]!.target === "REJECT");
});

test("says so when the servers of Tailscale cannot be reached", async () => {
  const { state, options } = backend();
  state.settings.tailscale = true;
  state.tailnet = { state: "on", login: "", network: "home.example", entered: " home.example" };
  state.tailnetDevices[0]!.online = false;
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-settings");
  await app.press("id:settings-tailscale");
  await app.waitUntil(() => app.texts().some((s) => s.startsWith("连不上 Tailscale 的服务器")));
  // Who runs the network themselves has another place for that.
  expect(app.layout("id:tailscale-console")).not.toBeNull();
  state.settings.tailscaleServer = "https://hs.example";
  await app.press("id:tailscale-routes");
  await app.waitUntil(() => app.layout("id:tailscale-console") === null);
});

test("lists the devices of the Tailscale network with their connections", async () => {
  const { state, options } = backend();
  Object.assign(state.settings, { tailscale: true, autoStart: true });
  state.tailnet = { state: "on", login: "", network: "home.example", entered: " home.example" };
  const incoming = { ...connection, id: "in", source: "100.64.0.3:5000", host: "127.0.0.1:5900", process: "" };
  const incoming6 = { ...incoming, id: "in6", source: "[fd7a:115c:a1e0::3]:5000", host: "::1:5901" };
  const through = { ...incoming, id: "through", host: "a.example:443" };
  const outgoing = { ...connection, id: "out", host: "nas.home.example:443", chain: ["TAILSCALE"] };
  const beyond = { ...connection, id: "far", host: "10.0.0.8:80", chain: ["TAILSCALE"] };
  const connections = [connection, incoming, incoming6, through, outgoing, beyond];
  state.poll = () => ({ upload: 0, download: 0, uploadRate: 0, downloadRate: 0, connections });
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-connections");
  await app.clock!.runFor(1000);
  // One that connects to this Mac has a name in the list of all, too.
  await app.waitUntil(() => app.texts().includes("phone"));
  await app.press("id:show-tailnet");
  await app.waitFor("text:mac（这台电脑）");
  await app.waitFor("text:直连 · 5 ms");
  expect(state.calls.filter((c) => c.startsWith("ping"))).toEqual(["ping nas.home.example"]);
  const texts = app.texts();
  const at = (text: string) => texts.indexOf(text);
  expect(at("nas")).toBeLessThan(at("curl 连接它的端口 443"));
  expect(at("curl 连接它的端口 443")).toBeLessThan(at("phone"));
  expect(at("phone")).toBeLessThan(at("连接这台电脑的端口 5900"));
  expect(at("phone")).toBeLessThan(at("连接这台电脑的端口 5901"));
  expect(at("phone")).toBeLessThan(at("经这台电脑访问 a.example:443"));
  expect(at("共享的网段")).toBeLessThan(at("curl 连接 10.0.0.8:80"));
  expect(texts).toContain("上次 2026-01-02 " + new Date("2026-01-02T03:04:05Z").toTimeString().slice(0, 5));
  await app.press("id:tailnet-nas");
  await app.waitFor("text:fd7a:115c:a1e0::2");
  for (const text of ["直连 · 5 ms，192.168.1.9:41641", "me@mail.example", "2099-01-02 到期"])
    expect(app.texts()).toContain(text);
  await app.press("id:copy-device");
  await app.press("id:close-device");
  // Without the network there is only the way to it.
  state.tailnet = { state: "login", login: "", network: "", entered: "" };
  await app.clock!.runFor(3000);
  await app.waitUntil(() => app.texts().some((s) => s.startsWith("在设置里连接 Tailscale")));
  await app.press("id:open-tailscale");
  await app.waitFor("id:tailscale");
});

test("tells how a phone was reached while it was connected, and what to do about a relay", async () => {
  const { state, options } = backend();
  Object.assign(state.settings, { tailscale: true, autoStart: true });
  state.tailnet = { state: "on", login: "", network: "home.example", entered: " home.example" };
  const link = { direct: false, via: "hkg", delay: 240.2 };
  state.tailnetDevices[2]!.last = { link, at: Date.now() };
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-connections");
  await app.press("id:show-tailnet");
  await app.press("id:tailnet-phone");
  await app.waitUntil(() => app.texts().some((s) => s.startsWith("中继 hkg · 240 ms，")));
  await app.waitUntil(() => app.texts().some((s) => s.includes("没有公网 IPv6")));
  await app.press("id:close-device");
  state.hasIpv6 = true;
  await app.press("id:tailnet-phone");
  await app.waitUntil(() => app.texts().some((s) => s.includes("有公网 IPv6，可能是对方")));
  await app.press("id:close-device");
  // One that is reached directly needs no advice.
  await app.press("id:tailnet-nas");
  await app.waitFor("text:fd7a:115c:a1e0::2");
  expect(app.texts().some((s) => s.includes("公网 IPv6"))).toBe(false);
});

test("connects to the relays of the Tailscale network by a node", async () => {
  const { state, options } = backend();
  Object.assign(state.settings, { tailscale: true });
  state.tailnet = { state: "on", login: "", network: "home.example", entered: " home.example" };
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-settings");
  await app.press("id:settings-tailscale");
  await app.waitUntil(() => app.texts().some((s) => s.startsWith("不能直连的设备")));
  await app.press("id:tailscale-relay");
  // What is blocked reaches no relay.
  expect(app.texts()).not.toContain("拦截");
  await app.press("text:A / JP");
  await app.waitUntil(() => state.settings.tailscaleRelay === "A / JP");
  await app.waitUntil(() => app.texts().some((s) => s.startsWith("这条线路不通时")));
  await app.press("id:tailscale-relay");
  await app.press("text:直连");
  await app.waitUntil(() => state.settings.tailscaleRelay === "");
});

test("keeps to one port for direct connections, for a router that forwards it", async () => {
  const { state, options } = backend();
  Object.assign(state.settings, { tailscale: true });
  state.tailnet = { state: "on", login: "", network: "home.example", entered: " home.example" };
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:page-settings");
  await app.press("id:settings-tailscale");
  await app.press("id:edit-tailscale-direct");
  await app.type("id:tailscale-direct", "80");
  await app.press("id:save-tailscale-direct");
  await app.waitUntil(() => app.texts().some((s) => s.startsWith("请填写一个 1024 到 65535")));
  await app.clear("id:tailscale-direct");
  await app.type("id:tailscale-direct", "41641");
  await app.press("id:save-tailscale-direct");
  await app.waitUntil(() => state.settings.tailscaleDirectPort === 41641);
  await app.waitUntil(() => app.texts().some((s) => s.startsWith("UDP 41641。")));
  await app.press("id:edit-tailscale-direct");
  await app.clear("id:tailscale-direct");
  await app.press("id:save-tailscale-direct");
  await app.waitUntil(() => state.settings.tailscaleDirectPort === null);
});

test("says why a node can never answer", async () => {
  const { state, options } = backend();
  const members = [
    { name: "A / HK", delay: 20 },
    { name: "A / JP", delay: 0, problem: "ipv4" },
    { name: "A / US", delay: 0, problem: "unknown" },
  ];
  state.groups = state.groups.map((g) => (g.name === "NODE" ? { ...g, members } : g));
  const app = await open("./src/Preview.tsx", options);
  await app.press("id:toggle");
  await app.press("id:page-nodes");
  await app.waitFor("text:服务器没有 IPv4 地址");
  expect(app.texts()).toContain("服务器的域名不存在");
});
