// The routing rules as the window shows them.
import { batch, Storage } from "nsh";
import { Rules, type Condition, type Rule, type RuleGroup, type Way } from "app-native";
import { message, refreshGroups } from "./kernel";
import { loadRuleSets } from "./rule-sets";
import { state } from "./state";

/** Where the collapsed groups are stored. */
const COLLAPSED = "rules.collapsed";
const NAMES: Record<string, string> = { DIRECT: "直连", REJECT: "拦截" };

const [rules, setRules] = state<Rule[]>([]);
/** Since when the connections of each rule are counted, in unix milliseconds. */
const [hitsSince, setHitsSince] = state(0);
/** What the user says about the groups the rules are in. */
const [ruleGroups, setRuleGroups] = state<RuleGroup[]>([]);
/** The names of the groups that show their title alone. */
const [collapsed, setCollapsed] = state<string[]>([]);
const [targets, setTargets] = state<string[]>([]);
const [rulesProblem, setRulesProblem] = state("");
const [saving, setSaving] = state(false);
/** Where the address looked up last goes. */
const [way, setWay] = state<Way | null>(null);
const [finding, setFinding] = state(false);
/** The last change, for the page to tell; `removed` is the key of a rule that can come back. */
const [done, setDone] = state<{ text: string; removed?: string } | null>(null);
export { collapsed, done, finding, hitsSince, ruleGroups, rules, rulesProblem, saving, targets, way };

export const targetName = (target: string) => NAMES[target] ?? target;

/** For a page as it opens: what went wrong or was found before is no longer news. */
export function openRules() {
  setRulesProblem("");
  setWay(null);
  setDone(null);
  void loadRuleSets();
  void loadRules().catch((e) => setRulesProblem(message(e)));
}

async function loadRules() {
  const [nextRules, nextGroups, nextTargets, since, folded] = await Promise.all([
    Rules.list(),
    Rules.groups(),
    Rules.targets(),
    Rules.hitsSince(),
    Storage.getItem(COLLAPSED),
  ]);
  batch(() => {
    setCollapsed(folded ? (JSON.parse(folded) as string[]) : []);
    setRules(nextRules);
    setRuleGroups(nextGroups);
    setTargets(nextTargets);
    setHitsSince(since);
  });
}

/** Counts the connections of each rule anew. */
export async function clearHits() {
  await Rules.clearHits().catch((e) => setRulesProblem(message(e)));
  await loadRules().catch(() => {});
}

/** Shows the groups of these names by their title alone. */
export function collapse(names: string[]) {
  setCollapsed(names);
  Storage.setItem(COLLAPSED, JSON.stringify(names)).catch(() => {});
}

export interface NewRule {
  condition: Condition;
  target: string;
  note?: string;
  /** Without one the rule goes before all others. */
  group?: string;
}

export async function addRule({ condition, target, note = "", group = "" }: NewRule): Promise<boolean> {
  const added = await save(() => Rules.add(condition, target, note, group));
  if (added) setDone({ text: `已添加「${condition.value}」走 ${targetName(target)}，对新连接生效` });
  return added;
}

export const setTarget = (key: string, target: string) => save(() => Rules.setTarget(key, target));
export const editRule = (key: string, condition: Condition | null, note: string) =>
  save(() => Rules.edit(key, condition, note));
export const moveRule = (key: string, before: string | null) => save(() => Rules.moveBefore(key, before));
export const assignRule = (key: string, group: string) => save(() => Rules.assign(key, group));
export const shiftGroup = (name: string, up: boolean) => save(() => Rules.shiftGroup(name, up));

export async function editGroup(name: string, newName: string, detail: string): Promise<boolean> {
  const edited = await save(() => Rules.editGroup(name, newName, detail));
  if (edited && collapsed().includes(name)) collapse(collapsed().map((n) => (n === name ? newName.trim() : n)));
  return edited;
}

export async function removeRule(rule: Rule) {
  if (await save(() => Rules.remove(rule.key))) setDone({ text: `已删除「${rule.value}」`, removed: rule.key });
}

/** Puts the removed rule back. */
export const undoRemove = (key: string) => save(() => Rules.putBack(key));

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
  setDone(null);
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
