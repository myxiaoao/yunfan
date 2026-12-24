// The kernel's state, shared by the window and the tray.
import { cleanup, signal } from "nsh";
import { Kernel, type Group, type Snapshot } from "app-native";
import { notify } from "./notify";

export type Status =
  | { kind: "stopped" }
  | { kind: "starting" }
  | { kind: "running" }
  | { kind: "failed"; reason: string };

export type Page = "nodes" | "connections" | "rules" | "subscriptions" | "logs" | "settings";

const REFRESH_MS = 1000;
/** A kernel that ends this often within the time is not started again. */
const MAX_CRASHES = 3;
const CRASH_WINDOW_MS = 5 * 60_000;
const EMPTY: Snapshot = { upload: 0, download: 0, connections: [] };

export const page = signal<Page>("nodes");
export const status = signal<Status>({ kind: "stopped" });
export const snapshot = signal<Snapshot>(EMPTY);
export const groups = signal<Group[]>([]);
/** The groups whose delay test runs. */
export const testing = signal<string[]>([]);

const isRunning = () => status().kind === "running";

export function statusText(): string {
  const now = status();
  switch (now.kind) {
    case "stopped":
      return "未运行";
    case "starting":
      return "正在启动";
    case "running":
      return "运行中";
    case "failed":
      return `内核出错：${now.reason}`;
  }
}

export async function toggle() {
  const kind = status().kind;
  if (kind === "starting") return;
  if (kind === "running") {
    end({ kind: "stopped" });
    await Kernel.stop();
    return;
  }
  await start();
}

async function start() {
  status.set({ kind: "starting" });
  try {
    await Kernel.start();
    status.set({ kind: "running" });
    await refreshGroups();
    // Not awaited: the nodes page and the tray show the results as they come.
    void Kernel.test(null).then(refreshGroups, () => {});
  } catch (e) {
    end({ kind: "failed", reason: message(e) });
  }
}

let crashes: number[] = [];

/** Starts a kernel that ended by itself again: without it the traffic goes around the proxy. */
async function recover(reason: string) {
  const now = Date.now();
  crashes = [...crashes.filter((t) => now - t < CRASH_WINDOW_MS), now];
  snapshot.set(EMPTY);
  if (crashes.length >= MAX_CRASHES) {
    end({ kind: "failed", reason });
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
  if (next && isRunning() && JSON.stringify(next) !== JSON.stringify(groups())) groups.set(next);
}

export async function select(group: string, member: string) {
  await Kernel.select(group, member).catch(() => {});
  await refreshGroups();
}

export async function test(group: string) {
  if (testing().includes(group)) return;
  testing.set([...testing(), group]);
  await Kernel.test(group).catch(() => {});
  await refreshGroups();
  testing.set(testing().filter((g) => g !== group));
}

/** Follows the kernel while the caller lives, and reads only what the window shows. */
export function keepFresh(shown: () => boolean) {
  let busy = false;
  const timer = setInterval(async () => {
    if (busy || !isRunning()) return;
    busy = true;
    try {
      const next = await Kernel.poll(shown() && page() === "connections");
      // The user may have stopped it meanwhile.
      if (next && isRunning()) snapshot.set(next);
      if (shown() && page() === "nodes") await refreshGroups();
    } catch (e) {
      if (isRunning()) await recover(message(e));
    } finally {
      busy = false;
    }
  }, REFRESH_MS);
  cleanup(() => clearInterval(timer));
}

function end(next: Status) {
  status.set(next);
  snapshot.set(EMPTY);
  groups.set([]);
}

export const message = (e: unknown) => (e instanceof Error ? e.message : String(e));
