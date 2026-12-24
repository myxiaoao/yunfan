// The rule sets as the window shows them, and their downloads.
import { cleanup } from "nsh";
import { RuleSets, type RuleSet } from "app-native";
import { message, status } from "./kernel";
import { state } from "./state";

const DUE_CHECK_MS = 60_000;
/** Stands for all sets among those that are downloaded now. */
export const ALL_SETS = "";

const [ruleSets, setRuleSets] = state<RuleSet[]>([]);
/** The names of the sets that are downloaded now. */
const [updating, setUpdating] = state<string[]>([]);
/** Why the sets could not be read or asked for. A failed download is in its set. */
const [ruleSetsProblem, setRuleSetsProblem] = state("");
/** Whether one is added or removed now. */
const [changingSets, setChangingSets] = state(false);
export { changingSets, ruleSets, ruleSetsProblem, updating };

export async function loadRuleSets() {
  try {
    setRuleSets(await RuleSets.list());
  } catch (e) {
    setRuleSetsProblem(message(e));
  }
}

/** Downloads one set, or [`ALL_SETS`]. */
export async function updateRuleSet(name: string) {
  if (updating().includes(name)) return;
  setUpdating([...updating(), name]);
  setRuleSetsProblem("");
  try {
    await RuleSets.update(name || null);
  } catch (e) {
    setRuleSetsProblem(message(e));
  } finally {
    await loadRuleSets();
    setUpdating(updating().filter((n) => n !== name));
  }
}

/** Downloads and adds one; whether it could. */
export async function addRuleSet(name: string, url: string): Promise<boolean> {
  return act(() => RuleSets.add(name, url));
}

export const removeRuleSet = (name: string) => act(() => RuleSets.remove(name));

async function act(action: () => Promise<unknown>): Promise<boolean> {
  if (changingSets()) return false;
  setChangingSets(true);
  setRuleSetsProblem("");
  try {
    await action();
    return true;
  } catch (e) {
    setRuleSetsProblem(message(e));
    return false;
  } finally {
    await loadRuleSets();
    setChangingSets(false);
  }
}

/** Downloads the sets whose time has come, while the caller lives and the kernel runs. */
export function keepRuleSets() {
  let busy = false;
  void loadRuleSets();
  const timer = setInterval(async () => {
    if (busy || status().kind !== "running") return;
    busy = true;
    // What fails is in its set, and tried again later.
    if (await RuleSets.updateDue().catch(() => false)) await loadRuleSets();
    busy = false;
  }, DUE_CHECK_MS);
  cleanup(() => clearInterval(timer));
}
