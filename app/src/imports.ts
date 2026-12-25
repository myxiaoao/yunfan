// Bringing in the config of another program: first a look at what it adds, then the import.
import { Imports, type ImportReport } from "app-native";
import { loadExits } from "./exits";
import { message, refreshGroups } from "./kernel";
import { reloadRules } from "./rules";
import { state } from "./state";
import { load } from "./subscriptions";

const [report, setReport] = state<ImportReport | null>(null);
/** Whether `report` is of what was done, and not of what would be. */
const [isImported, setImported] = state(false);
const [importing, setImporting] = state<"look" | "add" | null>(null);
const [importProblem, setImportProblem] = state("");
export { importing, importProblem, isImported, report };

/** Shows what a file or an address would add. */
export const look = (from: string) => run("look", () => Imports.look(from));

/** Adds what is shown. */
export async function addImport() {
  const done = await run("add", () => Imports.add());
  if (!done) return;
  await Promise.all([load(), reloadRules(), loadExits()]).catch(() => {});
  await refreshGroups();
}

export function closeImport() {
  setReport(null);
  setImportProblem("");
}

/** Whether it succeeded. */
async function run(what: "look" | "add", action: () => Promise<ImportReport>): Promise<boolean> {
  if (importing()) return false;
  setImporting(what);
  setImportProblem("");
  try {
    setReport(await action());
    setImported(what === "add");
    return true;
  } catch (e) {
    if (what === "look") setReport(null);
    setImportProblem(message(e));
    return false;
  } finally {
    setImporting(null);
  }
}

/** `12 个节点、3 个策略组、45 条规则`: what there is of each. */
export function summaryOf(r: ImportReport): string {
  const counts = [
    [r.nodes, "个节点"],
    [r.subscriptions.length, "个订阅"],
    [r.groups.length, "个策略组"],
    [r.sets, "个规则集"],
    [r.rules, "条规则"],
  ] as const;
  const some = counts.filter(([count]) => count > 0).map(([count, unit]) => `${count} ${unit}`);
  return some.join("、") || "没有新内容";
}
