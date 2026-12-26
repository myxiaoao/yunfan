// The subscriptions as the window shows them.
import { cleanup } from "nsh";
import { Subscriptions, type Subscription } from "app-native";
import { linesOf } from "./groups";
import { message, refreshGroups } from "./kernel";
import { state } from "./state";

const DUE_CHECK_MS = 60_000;

const [subscriptions, setSubscriptions] = state<Subscription[]>([]);
/** Whether they were read: before that, none does not mean that there are none. */
const [isLoaded, setLoaded] = state(false);
/** Why the last action failed. */
const [problem, setProblem] = state("");
/** What an action is running for: a subscription's id, or "add". */
const [busy, setBusy] = state<string[]>([]);
export { busy, isLoaded, problem, subscriptions };

export async function load() {
  setSubscriptions(await Subscriptions.list());
  setLoaded(true);
}

/** Runs one action at a time for `key`; whether it succeeded. */
export async function act(key: string, action: () => Promise<unknown>): Promise<boolean> {
  if (busy().includes(key)) return false;
  setBusy([...busy(), key]);
  setProblem("");
  try {
    await action();
    return true;
  } catch (e) {
    setProblem(message(e));
    return false;
  } finally {
    await load().catch((e) => setProblem(message(e)));
    await refreshGroups();
    setBusy(busy().filter((k) => k !== key));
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

/** Takes nodes of a subscription out of use, or brings them back. */
export const hideNodes = (id: string, keys: string[], hidden: boolean) =>
  act(id, () => Subscriptions.hideNodes(id, keys, hidden));

/** Takes a node out of use, by its name among the members of the groups. */
export async function hideNode(member: string) {
  const { source, title } = linesOf(member);
  const subscription = subscriptions().find((s) => s.name === source);
  if (subscription) await hideNodes(subscription.id, [title], true);
}
