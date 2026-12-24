// The subscriptions as the window shows them.
import { cleanup, signal } from "nsh";
import { Subscriptions, type Subscription } from "app-native";
import { message, refreshGroups } from "./kernel";

const DUE_CHECK_MS = 60_000;

export const subscriptions = signal<Subscription[]>([]);
/** Why the last action failed. */
export const problem = signal("");
/** What an action is running for: a subscription's id, or "add". */
export const busy = signal<string[]>([]);

export async function load() {
  subscriptions.set(await Subscriptions.list());
}

/** Runs one action at a time for `key`; whether it succeeded. */
export async function act(key: string, action: () => Promise<unknown>): Promise<boolean> {
  if (busy().includes(key)) return false;
  busy.set([...busy(), key]);
  problem.set("");
  try {
    await action();
    return true;
  } catch (e) {
    problem.set(message(e));
    return false;
  } finally {
    await load().catch((e) => problem.set(message(e)));
    await refreshGroups();
    busy.set(busy().filter((k) => k !== key));
  }
}

/** Downloads the subscriptions whose time has come, while the caller lives. */
export function keepUpdated() {
  const check = async () => {
    // A failed download is in its subscription, and is tried again when the interval is over.
    if (!(await Subscriptions.updateDue().catch(() => false))) return;
    await load().catch(() => {});
    await refreshGroups();
  };
  void check();
  const timer = setInterval(check, DUE_CHECK_MS);
  cleanup(() => clearInterval(timer));
}
