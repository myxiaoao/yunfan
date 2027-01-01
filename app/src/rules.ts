// The routing rules as the window shows them.
import { batch, Storage } from "nsh";
import { Rules, type Condition, type Rule, type RuleGroup, type Way } from "app-native";
import { SERVICES } from "./common";
import { duration } from "./format";
import { counted, t } from "./i18n";
import { isRunning, message, mode, refreshGroups } from "./kernel";
import { targetName } from "./names";
import { loadRuleSets } from "./rule-sets";
import { state } from "./state";
import { glide } from "./ui/motion";

/** Where the collapsed groups are stored. */
const COLLAPSED = "rules.collapsed";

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
const [done, setDone] = state<{ text: string; removed?: string; undo?: () => Promise<unknown> } | null>(null);
export { collapsed, done, finding, hitsSince, ruleGroups, rules, rulesProblem, saving, targets, way };

/** Whether the rules of a group do not count for now. */
export const isPaused = (group: string) => ruleGroups().some((g) => g.name === group && !g.on);

/** Whether a rule does not count for now, by itself or with its group. */
export const isOff = (rule: Rule) => !rule.on || isPaused(rule.group);

export { targetName };

/** Rules in a row that are in one group, or in none. */
export interface Run {
  name: string;
  rules: Rule[];
}

export function runsOf(list: Rule[]): Run[] {
  const runs: Run[] = [];
  for (const rule of list) {
    const last = runs.at(-1);
    if (last && last.name === rule.group) last.rules.push(rule);
    else runs.push({ name: rule.group, rules: [rule] });
  }
  return runs;
}

/** Whether it is the rule that takes what no other did. It is in no group. */
export const isRest = (r: Rule) => r.key === "final";

/** All of them, in the order the kernel goes by. Others can stand between two of one name. */
export const allRuns = () => runsOf(rules().filter((r) => !isRest(r)));

/** The place among them of the one that a rule is in. */
export const placeOf = (key: string) => allRuns().findIndex((run) => run.rules.some((r) => r.key === key));

/** `5 条 · 全部拦截`, or how many there are when they go to different places. */
export function summaryOf(run: Run): string {
  const count = counted("short", run.rules.length);
  if (isPaused(run.name)) return t("rules.paused", { rules: count });
  const ways = new Set(run.rules.map((r) => r.target));
  if (ways.size !== 1) return count;
  const { target } = run.rules[0]!;
  const name = targetName(target);
  if (run.rules.length === 1) return `${count} · ${name}`;
  // "All Direct" is a way to go, and a group is a place to go to.
  return `${count} · ${name === target ? t("rules.allTo", { target }) : t("rules.all") + name}`;
}

/** How long the page tells of a change that needs no answer. */
const DONE_MS = 5000;
let doneTimer: ReturnType<typeof setTimeout> | undefined;

/** Tells of a change: for a moment, or until it is closed when it can be undone. */
function tell(change: ReturnType<typeof done>) {
  clearTimeout(doneTimer);
  setDone(change);
  if (change && !change.removed && !change.undo) doneTimer = setTimeout(dismissDone, DONE_MS);
}

export function dismissDone() {
  glide();
  tell(null);
}

/** For a page as it opens: what went wrong or was found before is no longer news. */
export function openRules() {
  setRulesProblem("");
  setWay(null);
  tell(null);
  void loadRuleSets();
  void loadRules().catch((e) => setRulesProblem(message(e)));
}

/** `moves` when the rules in sight are about to go to other places. */
async function loadRules(moves = false) {
  const [nextRules, nextGroups, nextTargets, since, folded] = await Promise.all([
    Rules.list(),
    Rules.groups(),
    Rules.targets(),
    Rules.hitsSince(),
    Storage.getItem(COLLAPSED),
  ]);
  if (moves) glide();
  batch(() => {
    setCollapsed(folded ? (JSON.parse(folded) as string[]) : []);
    setRules(nextRules);
    setRuleGroups(nextGroups);
    setTargets(nextTargets);
    setHitsSince(since);
  });
  followEnds(nextRules);
}

/** How long the kernel takes at most to drop a rule that ended. */
const DROP_MS = 3000;
let endTimer: ReturnType<typeof setTimeout> | undefined;

/** Reads the rules again when one ends, and each minute before that: the page shows what is left. */
function followEnds(all: Rule[]) {
  clearTimeout(endTimer);
  const next = Math.min(...all.flatMap((r) => (r.until == null ? [] : [r.until])));
  if (next === Infinity) return;
  endTimer = setTimeout(() => void reloadRules(), Math.min(60_000, Math.max(0, next - Date.now()) + DROP_MS));
}

/** The rules that never match, by their keys, with those that take their traffic; `null` before a look. */
const [covered, setCovered] = state<Map<string, string[]> | null>(null);
export { covered };

export async function loadCovered() {
  try {
    setCovered(new Map((await Rules.covered()).map((c) => [c.key, c.by])));
  } catch (e) {
    setCovered(new Map());
    setRulesProblem(message(e));
  }
}

/** For a change that was made elsewhere. */
export const reloadRules = () => loadRules(true).catch(() => {});

/** Counts the connections of each rule anew. */
export async function clearHits() {
  await Rules.clearHits().catch((e) => setRulesProblem(message(e)));
  await loadRules().catch(() => {});
}

/** Shows the groups of these names by their title alone. */
export function collapse(names: string[]) {
  glide();
  setCollapsed(names);
  Storage.setItem(COLLAPSED, JSON.stringify(names)).catch(() => {});
}

/** Stands among the kinds of conditions for one of the common services. */
export const SERVICE = "service";

export interface NewRule {
  condition: Condition;
  target: string;
  note?: string;
  /** Without one the rule goes before all others. */
  group?: string;
  /** It ends after this time, and the one it stood in for decides again. */
  minutes?: number | null;
}

/** Kinds of which several values can stand in one text; a program's name can have a space in it. */
export const MANY_KINDS = ["domain_suffix", "domain", "domain_keyword", "ip_cidr", "port"];
/** Those in a text, one to a line or with a comma or a space between them. */
export const valuesIn = (text: string) => text.split(/[\s,，、;；]+/).filter((v) => v !== "");

/** Adds one for each value in the text, or with a name for a `set`, a new set of them with one rule. */
export async function addRules({ condition, target, note = "", group = "", minutes }: NewRule, set: string) {
  const values = valuesIn(condition.value);
  if (!values.length) return refuse(t("rules.needsValue"));
  const added = await save(() => Rules.addMany(condition.kind, values, set, target, note, group, minutes ?? null));
  if (!added) return false;
  if (set.trim()) void loadRuleSets();
  const to = targetName(target);
  const name = set.trim();
  const text = name
    ? t("rules.addedSet", { name, items: counted("item", values.length), target: to })
    : t("rules.addedMany", { rules: counted("rule", values.length), target: to });
  tell({ text: text + startOf(group, minutes) });
  return true;
}

/** From when on a new rule counts, to go on with. */
function startOf(group: string, minutes?: number | null): string {
  if (isRunning() && mode() !== "rule") return t("rules.afterMode");
  if (minutes) return "";
  return isPaused(group) ? t("rules.afterGroup", { name: group }) : t("rules.now");
}

export async function addRule({ condition, target, note = "", group = "", minutes }: NewRule): Promise<boolean> {
  const service = condition.kind === SERVICE && SERVICES.find((s) => s.label === condition.value);
  if (condition.kind === SERVICE && !service) return refuse(t("rules.needsService"));
  const added = await save(() => {
    if (service) return Rules.addForSets(service.sets, target, note || service.label, group, minutes ?? null);
    return minutes ? Rules.addFor(condition, target, note, minutes) : Rules.add(condition, target, note, group);
  });
  if (service) void loadRuleSets();
  const end = minutes ? t("rules.ends", { time: duration(minutes * 60_000) }) : "";
  if (added)
    tell({
      text: t("rules.added", {
        value: condition.value,
        target: targetName(target),
        effect: startOf(group, minutes) + end,
      }),
    });
  return added;
}

export const setTarget = (key: string, target: string) => save(() => Rules.setTarget(key, target));
/** Gives the key the rule has then, or `null` when that did not work. */
export const editRule = (key: string, condition: Condition | null, note: string) =>
  saveRule(() => Rules.edit(key, condition, note));
/** Lets a rule count, or not for now. */
export const setRuleOn = (key: string, on: boolean) => save(() => Rules.setOn(key, on));
/** Makes one stay that would end. */
export const keepRule = (key: string) => save(() => Rules.keep(key));
export const moveRule = (key: string, before: string | null) => save(() => Rules.moveBefore(key, before));
/** Gives the key the rule has then, or `null` when that did not work. */
export const assignRule = (key: string, group: string) => saveRule(() => Rules.assign(key, group));
/** Moves the run that a rule is in to this place among all. */
export const moveRun = (key: string, to: number) => save(() => Rules.moveGroup(key, to));

/** Lets the rules of a group count, or not for now. */
export async function setGroupOn(name: string, on: boolean) {
  if (await save(() => Rules.setGroupOn(name, on)))
    tell({ text: t(on ? "rules.groupOn" : "rules.groupOff", { name }) });
}

export const removeGroup = (name: string) => save(() => Rules.removeGroup(name));

export async function editGroup(name: string, newName: string, detail: string): Promise<boolean> {
  const edited = await save(() => Rules.editGroup(name, newName, detail));
  if (edited && collapsed().includes(name)) collapse(collapsed().map((n) => (n === name ? newName.trim() : n)));
  return edited;
}

export async function removeRule(rule: Rule) {
  const removed = await saveRule(() => Rules.remove(rule.key));
  if (removed !== null) tell({ text: t("rules.removed", { value: rule.value }), removed });
}

/** Tells of changes that an AI tool proposed and the user agreed to, on the page that has them. */
export function tellOfAgent(count: number, undo: () => Promise<unknown>) {
  tell({ text: t("rules.applied", { changes: counted("change", count) }), undo });
}

/** Takes back what is told of. */
export const undoChange = (undo: () => Promise<unknown>) => save(undo);

/** Puts the removed rule back. */
export const undoRemove = (removed: string) => save(() => Rules.putBack(removed));

/** Counts what was asked, as an answer may come after the next question. */
let questions = 0;

export async function findWay(text: string) {
  if (finding()) return;
  forgetWay();
  const question = questions;
  setFinding(true);
  setRulesProblem("");
  const answer = await Rules.lookup(text).then(
    (found) => () => setWay(found),
    (e) => () => setRulesProblem(message(e)),
  );
  if (question !== questions) return;
  answer();
  setFinding(false);
}

/** What was found is of another address, or of rules that changed since. */
export function forgetWay() {
  questions++;
  setWay(null);
  setFinding(false);
}

/** Says why something was not even tried. */
export function refuse(reason: string): false {
  setRulesProblem(reason);
  return false;
}

/** Whether the change was made. */
async function saveRule(change: () => Promise<string>): Promise<string | null> {
  let key = "";
  return (await save(async () => (key = await change()))) ? key : null;
}

async function save(change: () => Promise<unknown>): Promise<boolean> {
  if (saving()) return false;
  setSaving(true);
  tell(null);
  forgetWay();
  setRulesProblem("");
  try {
    await change();
    return true;
  } catch (e) {
    setRulesProblem(message(e));
    return false;
  } finally {
    await loadRules(true).catch((e) => setRulesProblem(message(e)));
    await refreshGroups();
    setSaving(false);
  }
}
