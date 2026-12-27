// The subscriptions as the window shows them.
import { cleanup } from "nsh";
import { Subscriptions, type Subscription } from "app-native";
import { loadExits } from "./exits";
import { linesOf } from "./groups";
import { message, refreshGroups } from "./kernel";
import { loadRuleSets } from "./rule-sets";
import { reloadRules } from "./rules";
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

/** Reads them as the app opens. Why that failed is told on the pages, which would else show that there are none. */
export const loadFirst = () => load().catch((e) => setProblem(message(e)));

/** Reads all that knows the nodes by their names, which have that of their subscription in them. */
async function reloadNodes() {
  try {
    await Promise.all([load(), loadExits().catch(() => {})]);
  } finally {
    await refreshGroups();
  }
}

/** Reads again all that a change of the config can touch. For those made elsewhere than on the page that shows
 * them: by an import, a backup or another program. */
export async function reloadAll() {
  await Promise.all([reloadNodes().catch(() => {}), reloadRules(), loadRuleSets()]);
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
    await reloadNodes().catch((e) => setProblem(message(e)));
    setBusy(busy().filter((k) => k !== key));
  }
}

/** Downloads the subscriptions whose time has come, while the caller lives. */
export function keepUpdated() {
  let isBusy = false;
  const check = async () => {
    // A download can take longer than the time between two looks.
    if (isBusy) return;
    isBusy = true;
    await update();
    isBusy = false;
  };
  const update = async () => {
    // A failed download is in its subscription, and is tried again when the interval is over.
    if (!(await Subscriptions.updateDue().catch(() => false))) return;
    await reloadNodes().catch(() => {});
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
