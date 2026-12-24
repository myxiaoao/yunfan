// The routing rules as the window shows them.
import { signal } from "nsh";
import { Rules, type Rule } from "app-native";
import { message, refreshGroups } from "./kernel";

export type Kind = "domain_suffix" | "process_name" | "ip_cidr";

const NAMES: Record<string, string> = { DIRECT: "直连", REJECT: "拦截" };

export const rules = signal<Rule[]>([]);
export const targets = signal<string[]>([]);
export const rulesProblem = signal("");
export const saving = signal(false);

export const targetName = (target: string) => NAMES[target] ?? target;

/** For a page as it opens: what went wrong before is no longer news. */
export function openRules() {
  rulesProblem.set("");
  void loadRules().catch((e) => rulesProblem.set(message(e)));
}

async function loadRules() {
  rules.set(await Rules.list());
  targets.set(await Rules.targets());
}

export const addRule = (kind: Kind, value: string, target: string) => save(() => Rules.add(kind, value, target));
export const setTarget = (key: string, target: string) => save(() => Rules.setTarget(key, target));
export const removeRule = (key: string) => save(() => Rules.remove(key));

/** Whether the change was made. */
async function save(change: () => Promise<unknown>): Promise<boolean> {
  if (saving()) return false;
  saving.set(true);
  rulesProblem.set("");
  try {
    await change();
    return true;
  } catch (e) {
    rulesProblem.set(message(e));
    return false;
  } finally {
    await loadRules().catch((e) => rulesProblem.set(message(e)));
    await refreshGroups();
    saving.set(false);
  }
}
