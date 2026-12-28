// Tells when a node the user chose stops answering, which otherwise only shows as pages that do not load.
import { cleanup, Storage } from "nsh";
import { Kernel, type Lost, type Switch } from "app-native";
import { t } from "./i18n";
import { attempt, groups, isRunning, message, mode, refreshGroups, status } from "./kernel";
import { targetName } from "./names";
import { notify } from "./notify";
import { settings } from "./settings";
import { state } from "./state";

const CHECK_MS = 60_000;
/** A node that missed one test is asked again sooner. */
const RETRY_MS = 10_000;
const MAX_MISSES = 3;
/** One that just came back may soon be gone again. */
const MIN_ANSWERS = 3;
/** Where the nodes that were left are stored. */
const AWAY = "health.away";

export interface Failure {
  node: string;
  /** The automatic group that can take over. */
  substitute: string | null;
}

/** A node that was left without asking, and the groups that used it. */
export interface Away {
  node: string;
  switches: Switch[];
}

const [away, setAway] = state<Away[]>([]);
const [found, setFailure] = state<Failure | null>(null);
/** Why the automatic group did not take over. */
const [failureProblem, setFailureProblem] = state("");
const [leaving, setLeaving] = state(false);
const [gone, setGone] = state<Lost[]>([]);
export { away, failureProblem, leaving };

/** The node that does not answer, for as long as something still goes through it. */
export const failure = () => {
  const now = found();
  return now && isRunning() && mode() !== "direct" && groups().some((g) => g.now === now.node) ? now : null;
};

/** The chosen nodes that are gone, while their groups still use what the kernel took instead. */
export const lost = () => gone().filter((l) => groups().some((g) => g.name === l.group && g.now === l.now));
export const dismissLost = () => setGone([]);

const LOST_MS = 5000;

async function lookForLost() {
  const more = await Kernel.takeLost().catch(() => []);
  if (!more.length) return;
  setGone([...gone().filter((l) => !more.some((m) => m.group === l.group)), ...more]);
  notify(
    t("health.lost"),
    more.map((l) => t("health.usesNow", { group: l.group, node: targetName(l.now) })).join(t("common.semicolon")),
    "node",
  );
}

let misses = new Map<string, number>();
/** How often in a row the nodes that were left answered. */
const answered = new Map<string, number>();

/** Tests the nodes in use while the caller lives. `isSeen` tells whether the window shows their delays. */
export function keepHealthy(isSeen: () => boolean) {
  let timer: ReturnType<typeof setTimeout>;
  let ended = false;
  const look = async () => {
    await check(isSeen());
    const isUnsure = [...misses.values()].some((n) => n < MAX_MISSES);
    if (!ended) timer = setTimeout(look, isUnsure ? RETRY_MS : CHECK_MS);
  };
  void Storage.getItem(AWAY).then(
    (stored) => stored && setAway(JSON.parse(stored) as Away[]),
    () => {},
  );
  timer = setTimeout(look, CHECK_MS);
  const lostTimer = setInterval(() => void lookForLost(), LOST_MS);
  cleanup(() => {
    ended = true;
    clearInterval(lostTimer);
    clearTimeout(timer);
  });
}

async function check(isSeen: boolean) {
  // Without the rules all of it still goes through a node, but for the mode that uses none.
  const applies = status().kind === "running" && mode() !== "direct";
  const failing = applies ? await Kernel.failingNodes(isSeen).catch(() => null) : [];
  // Without a network the nodes are not to blame.
  if (!failing) return;
  if (applies) await comeBack();
  misses = new Map(failing.map((node) => [node, (misses.get(node) ?? 0) + 1]));
  const node = failing.find((n) => (misses.get(n) ?? 0) >= MAX_MISSES);
  if (!node) return setFailure(null);
  // It was told already, but the user may let the automatic group take over since, or that can do so only now.
  const isKnown = node === found()?.node;
  if (isKnown && !settings().autoSwitch) return;
  if (!isKnown) void Kernel.noteFailure(node).catch(() => {});
  const substitute = await Kernel.substitute(node).catch(() => null);
  if (substitute && settings().autoSwitch && (await switchFrom(node, substitute))) return;
  if (isKnown) return;
  setFailureProblem("");
  setFailure({ node, substitute });
  notify(t("health.failed"), substitute ? t("health.failedDetail", { node, substitute }) : node, "node");
}

/** Lets the automatic group take over without asking; whether it could. */
async function switchFrom(node: string, substitute: string): Promise<boolean> {
  const switches = await Kernel.leave(node).catch(() => []);
  if (!switches.length) return false;
  misses.delete(node);
  // Some of its groups may have been given over before.
  const before = away().find((a) => a.node === node)?.switches ?? [];
  await remember([...away().filter((a) => a.node !== node), { node, switches: [...before, ...switches] }]);
  setFailure(null);
  await refreshGroups();
  notify(t("health.switched"), t("health.switchedDetail", { node, substitute }), "node");
  return true;
}

/** Goes back to the nodes that answer again, unless the user does not want it any more. */
async function comeBack() {
  for (const { node } of away()) {
    // A node that is gone answers no more.
    const answers = await Kernel.answers(node).catch(() => null);
    const count = answers ? (answered.get(node) ?? 0) + 1 : 0;
    answered.set(node, count);
    if (answers === null || !settings().autoSwitch) await remember(away().filter((a) => a.node !== node));
    else if (count >= MIN_ANSWERS) await returnTo(node);
  }
}

/** Gives the groups the node back that failed. */
export async function returnTo(node: string) {
  const left = away().find((a) => a.node === node);
  if (!left) return;
  let hasReturned = false;
  const goBack = async () => void (hasReturned = await Kernel.comeBack(left.switches));
  // Still away, it is tried again at the next look.
  if (!(await attempt(t("health.notReturned", { node }), goBack))) return;
  answered.delete(node);
  await remember(away().filter((a) => a.node !== node));
  await refreshGroups();
  // The user chose others meanwhile.
  if (hasReturned) notify(t("health.returned"), node, "node");
}

/** Keeps them over a restart, after which the kernel still uses the automatic groups. */
async function remember(next: Away[]) {
  setAway(next);
  await Storage.setItem(AWAY, JSON.stringify(next)).catch(() => {});
}

/** Lets the automatic group take over from the node that fails. */
export async function leave() {
  const node = failure()?.node;
  if (!node || leaving()) return;
  setLeaving(true);
  setFailureProblem("");
  try {
    await Kernel.leave(node);
    misses.delete(node);
    setFailure(null);
  } catch (e) {
    setFailureProblem(message(e));
  } finally {
    await refreshGroups();
    setLeaving(false);
  }
}
