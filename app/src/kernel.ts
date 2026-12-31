// The kernel's state, shared by the window and the tray.
import { batch, cleanup, effect, untracked } from "nsh";
import { focusedWindow } from "nsh/desktop";
import { Kernel, Settings, type Group, type Memory, type Snapshot } from "app-native";
import { rate } from "./format";
import { t } from "./i18n";
import { targetName } from "./names";
import type { Page } from "./navigation";
import { askToNotify, notify } from "./notify";
import { noteRate } from "./rates";
import { state } from "./state";
import { glide } from "./ui/motion";

export type Status =
  { kind: "stopped" } | { kind: "starting" } | { kind: "running" } | { kind: "failed"; reason: string };

/** How the kernel chooses where traffic goes. */
export const MODES = [
  {
    mode: "rule",
    get label() {
      return t("mode.rule");
    },
  },
  {
    mode: "global",
    get label() {
      return t("mode.global");
    },
  },
  {
    mode: "direct",
    get label() {
      return t("mode.direct");
    },
  },
];

export const REFRESH_MS = 1000;
/** A kernel that ends this often within the time is not started again. */
const MAX_CRASHES = 3;
const CRASH_WINDOW_MS = 5 * 60_000;
const EMPTY: Snapshot = { upload: 0, download: 0, uploadRate: 0, downloadRate: 0, connections: [] };

const [status, setStatus] = state<Status>({ kind: "stopped" });
const [snapshot, setSnapshot] = state<Snapshot>(EMPTY);
const [groups, setGroups] = state<Group[]>([]);
const [mode, setShownMode] = state("rule");
/** Where most of the traffic goes in this mode: a group, or the direct way. */
const [mainWay, setMainWay] = state("");
/** Stands for all nodes among the groups whose delay test runs. */
export const ALL = "";
/** The groups, and the single nodes, whose delay test runs. */
const [testing, setTesting] = state<string[]>([]);
/** How many tests the user saw end, after which nodes are put in order again. */
const [tested, setTested] = state(0);
/** What the user asked for that did not happen, and why. */
const [failed, setFailed] = state<{ what: string; reason: string } | null>(null);
/** Whether the kernel is stopped only to start again. */
const [restarting, setRestarting] = state(false);
const [memory, setMemory] = state<Memory | null>(null);
/** Why the system's proxy could not be set. */
const [proxyProblem, setProxyProblem] = state("");
/** The same of its DNS servers. */
const [dnsProblem, setDnsProblem] = state("");
/** Whether something else changed the system's proxy, which is to lead here. */
const [proxyTaken, setProxyTaken] = state(false);
/** Whether the system asks the router for names, around the TUN. */
const [asksRouter, setAsksRouter] = state(false);
export {
  asksRouter,
  dnsProblem,
  failed,
  groups,
  mainWay,
  memory,
  mode,
  proxyProblem,
  proxyTaken,
  restarting,
  snapshot,
  status,
  tested,
  testing,
};

export const isRunning = () => status().kind === "running";

export const modeLabel = () => MODES.find((m) => m.mode === mode())?.label ?? mode();

/** The port another program holds, when that is why the kernel ended. */
export function takenPort(reason: string): number | null {
  if (!reason.includes("address already in use")) return null;
  return Number(/:(\d+): bind/.exec(reason)?.[1] ?? 0);
}

/** What the user can do about a reason the kernel gives in its own words. */
export function advice(reason: string): string {
  const port = takenPort(reason);
  if (port !== null) {
    const holder = /[（(](?:占用端口的是|the port is used by) (.+)[）)]$/.exec(reason)?.[1];
    const at = port ? t("kernel.port", { port }) : t("kernel.thePort");
    return holder ? t("kernel.heldBy", { port: at, holder }) : t("kernel.held", { port: at });
  }
  if (/格式错误|文件损坏|is damaged/.test(reason)) return t("kernel.restore");
  if (reason.includes("configure tun interface")) return t("kernel.noTun");
  return t("kernel.seeLog");
}

/** What people are to know first when the kernel is gone. */
const goesDirect = () => t("kernel.goesDirect");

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
  const now = status();
  // With no window there is nothing else to see it by, and the traffic goes on without a node.
  if (now.kind === "failed" && !focusedWindow()) notify(t("kernel.notStarted"), goesDirect() + advice(now.reason));
}

/** The last start, which may still go on. */
let starting: Promise<void> = Promise.resolve();
const start = () => (starting = launch());

async function launch() {
  setStatus({ kind: "starting" });
  try {
    await Kernel.start();
  } catch (e) {
    end({ kind: "failed", reason: message(e) });
    await syncProxy();
    return;
  }
  // Before it shows as running: whether it takes any traffic is told along with that.
  await syncProxy();
  setStatus({ kind: "running" });
  // Only now it is plain what the news would be about.
  void askToNotify();
  await refreshGroups();
  // Not awaited: the nodes page and the tray show the results as they come.
  void test(ALL);
}

/** Lets the system's proxy follow the kernel: one that points to no kernel cuts programs off. */
export async function syncProxy() {
  // What went wrong before stands until this is known to be better.
  const problem = await Settings.syncProxy().then(() => "", message);
  setProxyProblem(problem);
  setProxyTaken(false);
  await syncDns();
  if (dnsProblem() && !focusedWindow()) notify(t("kernel.dnsFailed"), dnsProblem(), "settings");
  if (problem && !focusedWindow()) notify(t("kernel.proxyFailed"), problem, "settings");
}

/** Lets the system's DNS servers follow the setting and the TUN. */
export async function syncDns() {
  setDnsProblem(await Settings.syncDns().then(() => "", message));
  setAsksRouter(false);
}

const SYSTEM_LOOK_MS = 10_000;

/** Looks whether the system asks the router for names, which the TUN then does not see. */
async function lookAtDns() {
  if (isRunning()) setAsksRouter(await Settings.asksRouter().catch(() => false));
}

/** Looks whether the system's proxy still leads here. It is not taken back: a VPN may need it. */
async function lookAtProxy() {
  if (!isRunning()) return;
  const taken = await Settings.proxyTaken().catch(() => false);
  if (taken === proxyTaken() || !isRunning()) return;
  setProxyTaken(taken);
  if (taken && !focusedWindow()) notify(t("kernel.proxyTaken"), t("kernel.proxyTakenDetail"), "settings");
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
    notify(t("kernel.stopped"), t("kernel.crashes", { direct: goesDirect(), reason }));
    return;
  }
  await start();
  const result = status();
  if (result.kind === "failed")
    notify(t("kernel.stopped"), t("kernel.notRestarted", { direct: goesDirect(), reason: result.reason }));
  else notify(t("kernel.restarted"), t("kernel.restartedDetail", { reason }));
}

/** The last restart, which the next one waits for: a setting may change while it goes on. */
let restarts: Promise<void> = Promise.resolve();
/** Starts the kernel anew, if it runs: settings it reads as it starts are then in use. */
export const restart = () => (restarts = restarts.catch(() => {}).then(startAnew));

async function startAnew() {
  // One that is starting read them before they changed.
  await starting;
  if (!isRunning()) return;
  setRestarting(true);
  try {
    await toggle();
    await toggle();
  } finally {
    setRestarting(false);
  }
}

/** Reads how much memory the app and the kernel take. */
export async function loadMemory() {
  setMemory(await Kernel.memory().catch(() => null));
}

/** The groups but for the delays, which change with each test. */
const choicesIn = (all: Group[]) => all.map((g) => [g.name, g.now, g.members.map((m) => m.name)]);

/** With no window `isSeen` is false, and new delays alone are not taken over: that makes the items of the
 * tray's menu again, which closes a submenu the user has open. */
export async function refreshGroups(isSeen = true) {
  if (!isRunning()) return;
  // While it reloads its config the kernel does not answer; the next refresh does.
  const next = await Kernel.groups().catch(() => null);
  const nextMode = await Kernel.mode().catch(() => null);
  const nextWay = nextMode && (await Kernel.mainWay(nextMode).catch(() => null));
  if (!isRunning()) return;
  batch(() => {
    const shown = (all: Group[]) => JSON.stringify(isSeen ? all : choicesIn(all));
    // An equal value would still rebuild the menu.
    if (next && shown(next) !== shown(groups())) setGroups(next);
    if (nextMode) setShownMode(nextMode);
    if (nextWay) setMainWay(nextWay);
  });
}

/** Closes one connection, or all without an `id`. */
export const disconnect = (id?: string) => attempt(t("kernel.notClosed"), () => Kernel.close(id ?? null));

/** Closes these connections; some may have ended meanwhile. */
export const disconnectAll = (ids: string[]) =>
  attempt(t("kernel.notClosed"), async () => {
    for (const id of ids) await Kernel.close(id);
  });

export const dismissFailed = () => setFailed(null);

/** Tells when what is asked for does not happen, in the window or, from the tray, outside it; whether it did. */
export async function attempt(what: string, action: () => Promise<unknown>): Promise<boolean> {
  const last = failed();
  setFailed(null);
  try {
    await action();
    return true;
  } catch (e) {
    // A kernel that was stopped meanwhile is no news.
    if (!isRunning()) return false;
    // One that is tried again and again is news once.
    if (!focusedWindow() && last?.what !== what) notify(what, message(e), "failed");
    setFailed({ what, reason: message(e) });
    return false;
  }
}

export async function setMode(next: string) {
  await attempt(t("kernel.modeFailed"), () => Kernel.setMode(next));
  await refreshGroups();
}

export async function select(group: string, member: string) {
  await attempt(t("kernel.notSwitched", { group, member: targetName(member) }), () => Kernel.select(group, member));
  await refreshGroups();
}

export async function test(group: string) {
  if (testing().includes(group)) return;
  setTesting([...testing(), group]);
  await attempt(t("kernel.testFailed"), () => Kernel.test(group || null));
  await refreshGroups();
  glide();
  batch(() => {
    setTested(tested() + 1);
    setTesting(testing().filter((g) => g !== group));
  });
}

/** Tests one node. The nodes stay in their order: the user has the pointer on one. */
export async function testNode(node: string) {
  if (testing().includes(node)) return;
  setTesting([...testing(), node]);
  await attempt(t("kernel.testFailed"), () => Kernel.answers(node));
  await refreshGroups();
  setTesting(testing().filter((n) => n !== node));
}

/** Without a window only the menu of the tray tells of the node and the mode, which also change by
 * themselves: every so many looks are enough for that. */
const UNSEEN_LOOKS = 10;
/** Nor does anything show what goes through, but for the speed beside the tray. */
const UNSEEN_POLLS = 5;

/** Follows the kernel while the caller lives. `shown` is the page in sight, if any; `listed` tells
 * whether it lists connections. Those of before stay when it does not, or a page would say there are none until the
 * next look. */
export function keepFresh(shown: () => Page | null, listed: () => boolean, showsSpeed: () => boolean) {
  let busy = false;
  let looks = 0;
  let unseen = 0;
  const look = async (isExtra: boolean) => {
    if (busy || !isRunning()) return;
    busy = true;
    try {
      // Each time all the same: whether it still runs, as the traffic goes around it otherwise.
      const isIdle = !shown() && !showsSpeed() && ++looks % UNSEEN_POLLS !== 0;
      const lists = listed();
      const next = await Kernel.poll(lists, isIdle);
      // The user may have stopped it meanwhile.
      if (next && isRunning()) {
        setSnapshot(lists ? next : { ...next, connections: snapshot().connections });
        // One for each second.
        if (!isExtra) noteRate(next);
      }
      // The sidebar names the node in use on every page.
      if (shown() || ++unseen % UNSEEN_LOOKS === 0) await refreshGroups(shown() !== null);
    } catch (e) {
      if (isRunning()) await recover(message(e));
    } finally {
      busy = false;
    }
  };
  const timer = setInterval(() => void look(false), REFRESH_MS);
  effect(() => {
    if (listed()) untracked(() => void look(true));
  });
  const systemTimer = setInterval(() => {
    void lookAtProxy();
    void lookAtDns();
  }, SYSTEM_LOOK_MS);
  cleanup(() => {
    clearInterval(timer);
    clearInterval(systemTimer);
  });
}

function end(next: Status) {
  batch(() => {
    setStatus(next);
    setSnapshot(EMPTY);
    setGroups([]);
  });
}

export const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

/** A speed of now. A dash would look like something is missing while the kernel runs and nothing goes through. */
export const rateNow = (n: number) => (isRunning() && !n ? "0 B/s" : rate(n));
