// The kernel's state, shared by the window and the tray.
import { batch, cleanup } from "nsh";
import { focusedWindow } from "nsh/desktop";
import { Kernel, Settings, type Group, type Snapshot } from "app-native";
import type { Page } from "./navigation";
import { notify } from "./notify";
import { state } from "./state";
import { glide } from "./ui/motion";

export type Status =
  { kind: "stopped" } | { kind: "starting" } | { kind: "running" } | { kind: "failed"; reason: string };

/** How the kernel chooses where traffic goes. */
export const MODES = [
  { mode: "rule", label: "按规则" },
  { mode: "global", label: "全局代理" },
  { mode: "direct", label: "全部直连" },
];

const REFRESH_MS = 1000;
/** A kernel that ends this often within the time is not started again. */
const MAX_CRASHES = 3;
const CRASH_WINDOW_MS = 5 * 60_000;
const EMPTY: Snapshot = { upload: 0, download: 0, uploadRate: 0, downloadRate: 0, connections: [] };

const [status, setStatus] = state<Status>({ kind: "stopped" });
const [snapshot, setSnapshot] = state<Snapshot>(EMPTY);
const [groups, setGroups] = state<Group[]>([]);
const [mode, setShownMode] = state("rule");
/** Stands for all nodes among the groups whose delay test runs. */
export const ALL = "";
/** The groups whose delay test runs. */
const [testing, setTesting] = state<string[]>([]);
/** How many tests the user saw end, after which nodes are put in order again. */
const [tested, setTested] = state(0);
/** What the user asked for that did not happen, and why. */
const [failed, setFailed] = state<{ what: string; reason: string } | null>(null);
/** Why the system's proxy could not be set. */
const [proxyProblem, setProxyProblem] = state("");
export { failed, groups, mode, proxyProblem, snapshot, status, tested, testing };

const isRunning = () => status().kind === "running";

export const modeLabel = () => MODES.find((m) => m.mode === mode())?.label ?? mode();

export function statusText(): string {
  const now = status();
  switch (now.kind) {
    case "stopped":
      return "未运行";
    case "starting":
      return "正在启动";
    case "running":
      // A mode that leaves the rules out is easy to forget.
      return mode() === "rule" ? "运行中" : `运行中 · ${modeLabel()}`;
    case "failed":
      return "内核出错";
  }
}

/** What the user can do about a reason the kernel gives in its own words. */
export function advice(reason: string): string {
  if (reason.includes("address already in use"))
    return "端口被其他软件占用。可以在设置中换一个代理端口，或退出占用它的软件后重试。";
  return "可以在日志中查看经过，或直接重试。";
}

export async function toggle() {
  const kind = status().kind;
  if (kind === "starting") return;
  if (kind === "running") {
    end({ kind: "stopped" });
    await Kernel.stop();
    await syncProxy();
    return;
  }
  await start();
}

async function start() {
  setStatus({ kind: "starting" });
  try {
    await Kernel.start();
    setStatus({ kind: "running" });
    await refreshGroups();
    // Not awaited: the nodes page and the tray show the results as they come.
    void test(ALL);
  } catch (e) {
    end({ kind: "failed", reason: message(e) });
  }
  await syncProxy();
}

/** Lets the system's proxy follow the kernel: one that points to no kernel cuts programs off. */
export async function syncProxy() {
  setProxyProblem("");
  await Settings.syncProxy().catch((e) => setProxyProblem(message(e)));
}

let crashes: number[] = [];

/** Starts a kernel that ended by itself again: without it the traffic goes around the proxy. */
async function recover(reason: string) {
  const now = Date.now();
  crashes = [...crashes.filter((t) => now - t < CRASH_WINDOW_MS), now];
  setSnapshot(EMPTY);
  if (crashes.length >= MAX_CRASHES) {
    end({ kind: "failed", reason });
    await syncProxy();
    notify("云帆已停止代理", `内核反复退出：${reason}`);
    return;
  }
  await start();
  const result = status();
  if (result.kind === "failed") notify("云帆已停止代理", `内核退出后无法重启：${result.reason}`);
  else notify("内核已自动重启", `刚才异常退出：${reason}`);
}

/** Puts settings the kernel reads as it starts to use, if it runs. */
export async function restart() {
  if (!isRunning()) return;
  await toggle();
  await toggle();
}

export async function refreshGroups() {
  if (!isRunning()) return;
  // While it reloads its config the kernel does not answer; the next refresh does.
  const next = await Kernel.groups().catch(() => null);
  // An equal value would still rebuild the tray's menu, which may be open.
  if (next && isRunning() && JSON.stringify(next) !== JSON.stringify(groups())) setGroups(next);
  const nextMode = await Kernel.mode().catch(() => null);
  if (nextMode && isRunning()) setShownMode(nextMode);
}

/** Closes one connection, or all without an `id`. */
export const disconnect = (id?: string) => attempt("没有断开连接", () => Kernel.close(id ?? null));

export const dismissFailed = () => setFailed(null);

/** Tells when what the user asked for does not happen, in the window or, from the tray, outside it. */
async function attempt(what: string, action: () => Promise<unknown>) {
  setFailed(null);
  try {
    await action();
  } catch (e) {
    // A kernel that was stopped meanwhile is no news.
    if (!isRunning()) return;
    setFailed({ what, reason: message(e) });
    if (!focusedWindow()) notify(what, message(e), "failed");
  }
}

export async function setMode(next: string) {
  await attempt("没有切换模式", () => Kernel.setMode(next));
  await refreshGroups();
}

export async function select(group: string, member: string) {
  await attempt(`${group} 没有切换到 ${member}`, () => Kernel.select(group, member));
  await refreshGroups();
}

export async function test(group: string) {
  if (testing().includes(group)) return;
  setTesting([...testing(), group]);
  await attempt("测速没有完成", () => Kernel.test(group || null));
  await refreshGroups();
  glide();
  batch(() => {
    setTested(tested() + 1);
    setTesting(testing().filter((g) => g !== group));
  });
}

/** Follows the kernel while the caller lives. `shown` is the page in sight, if any; `listed` tells
 * whether it lists connections. */
export function keepFresh(shown: () => Page | null, listed: () => boolean) {
  let busy = false;
  const timer = setInterval(async () => {
    if (busy || !isRunning()) return;
    busy = true;
    try {
      const next = await Kernel.poll(listed());
      // The user may have stopped it meanwhile.
      if (next && isRunning()) setSnapshot(next);
      // The sidebar names the node in use on every page.
      if (shown()) await refreshGroups();
    } catch (e) {
      if (isRunning()) await recover(message(e));
    } finally {
      busy = false;
    }
  }, REFRESH_MS);
  cleanup(() => clearInterval(timer));
}

function end(next: Status) {
  batch(() => {
    setStatus(next);
    setSnapshot(EMPTY);
    setGroups([]);
  });
}

export const message = (e: unknown) => (e instanceof Error ? e.message : String(e));
