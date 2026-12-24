// Tells when a node the user chose stops answering, which otherwise only shows as pages that do not load.
import { cleanup, signal } from "nsh";
import { Kernel } from "app-native";
import { message, mode, refreshGroups, status } from "./kernel";
import { notify } from "./notify";

const CHECK_MS = 60_000;
/** A node that missed one test is asked again sooner. */
const RETRY_MS = 10_000;
const MAX_MISSES = 3;

export interface Failure {
  node: string;
  /** The automatic group that can take over. */
  substitute: string | null;
}

export const failure = signal<Failure | null>(null);
/** Why the automatic group did not take over. */
export const failureProblem = signal("");
export const leaving = signal(false);

let misses = new Map<string, number>();

/** Tests the nodes in use while the caller lives. */
export function keepHealthy(checkMs = CHECK_MS, retryMs = RETRY_MS) {
  let timer: ReturnType<typeof setTimeout>;
  let ended = false;
  const look = async () => {
    await check();
    const isUnsure = [...misses.values()].some((n) => n < MAX_MISSES);
    if (!ended) timer = setTimeout(look, isUnsure ? retryMs : checkMs);
  };
  timer = setTimeout(look, checkMs);
  cleanup(() => {
    ended = true;
    clearTimeout(timer);
  });
}

async function check() {
  // The other modes leave the user's groups out.
  const applies = status().kind === "running" && mode() === "rule";
  const failing = applies ? await Kernel.failingNodes().catch(() => null) : [];
  // Without a network the nodes are not to blame.
  if (!failing) return;
  misses = new Map(failing.map((node) => [node, (misses.get(node) ?? 0) + 1]));
  const node = failing.find((n) => (misses.get(n) ?? 0) >= MAX_MISSES);
  if (!node) return failure.set(null);
  if (node === failure()?.node) return;
  const substitute = await Kernel.substitute(node).catch(() => null);
  failureProblem.set("");
  failure.set({ node, substitute });
  notify("节点没有响应", substitute ? `${node}，点击后可以切换到 ${substitute}` : node, "node");
}

/** Lets the automatic group take over from the node that fails. */
export async function leave() {
  const node = failure()?.node;
  if (!node || leaving()) return;
  leaving.set(true);
  failureProblem.set("");
  try {
    await Kernel.leave(node);
    misses.delete(node);
    failure.set(null);
  } catch (e) {
    failureProblem.set(message(e));
  } finally {
    await refreshGroups();
    leaving.set(false);
  }
}
