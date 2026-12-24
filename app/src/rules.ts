// The routing rules as the window shows them.
import { batch } from "nsh";
import { Rules, type Rule, type Way } from "app-native";
import { message, refreshGroups } from "./kernel";
import { state } from "./state";

export type Kind = "domain_suffix" | "process_name" | "ip_cidr";

const NAMES: Record<string, string> = { DIRECT: "直连", REJECT: "拦截" };

const [rules, setRules] = state<Rule[]>([]);
const [targets, setTargets] = state<string[]>([]);
const [rulesProblem, setRulesProblem] = state("");
const [saving, setSaving] = state(false);
/** Where the address looked up last goes. */
const [way, setWay] = state<Way | null>(null);
const [finding, setFinding] = state(false);
export { finding, rules, rulesProblem, saving, targets, way };

export const targetName = (target: string) => NAMES[target] ?? target;

/** For a page as it opens: what went wrong or was found before is no longer news. */
export function openRules() {
  setRulesProblem("");
  setWay(null);
  void loadRules().catch((e) => setRulesProblem(message(e)));
}

async function loadRules() {
  const [nextRules, nextTargets] = await Promise.all([Rules.list(), Rules.targets()]);
  batch(() => {
    setRules(nextRules);
    setTargets(nextTargets);
  });
}

export const addRule = (kind: Kind, value: string, target: string) => save(() => Rules.add(kind, value, target));
export const setTarget = (key: string, target: string) => save(() => Rules.setTarget(key, target));
export const editRule = (key: string, kind: Kind, value: string) => save(() => Rules.edit(key, kind, value));
export const moveRule = (key: string, before: string | null) => save(() => Rules.moveBefore(key, before));
export const removeRule = (key: string) => save(() => Rules.remove(key));

export async function findWay(text: string) {
  if (finding()) return;
  setFinding(true);
  setWay(null);
  setRulesProblem("");
  try {
    setWay(await Rules.lookup(text));
  } catch (e) {
    setRulesProblem(message(e));
  } finally {
    setFinding(false);
  }
}

/** Whether the change was made. */
async function save(change: () => Promise<unknown>): Promise<boolean> {
  if (saving()) return false;
  setSaving(true);
  setRulesProblem("");
  try {
    await change();
    return true;
  } catch (e) {
    setRulesProblem(message(e));
    return false;
  } finally {
    await loadRules().catch((e) => setRulesProblem(message(e)));
    await refreshGroups();
    setSaving(false);
  }
}
