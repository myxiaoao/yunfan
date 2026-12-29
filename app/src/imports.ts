// Bringing in the config of another program: first a look at what it adds, then the import.
import { Imports, type ImportReport } from "app-native";
import { counted, listed, t } from "./i18n";
import { isRunning, message } from "./kernel";
import { state } from "./state";
import { reloadAll, subscriptions } from "./subscriptions";

const [report, setReport] = state<ImportReport | null>(null);
/** Whether `report` is of what was done, and not of what would be. */
const [isImported, setImported] = state(false);
const [importing, setImporting] = state<"look" | "add" | null>(null);
const [importProblem, setImportProblem] = state("");
/** The id of the subscription it came along with, `SHIPPED`, or `null` for a file or an address. What keeps it from
 * being shown is told where it was asked for. */
const [importOwner, setImportOwner] = state<string | null>(null);
/** Whether what no rule takes is to go where the file sends it. */
const [takesRest, setTakesRest] = state(true);
export { importing, importOwner, importProblem, isImported, report, setTakesRest, takesRest };

/** Shows what a file or an address would add. */
export const look = (from: string) => lookFor(null, () => Imports.look(from));

/** Shows what came along with the nodes of a subscription. */
export const lookInto = (id: string) => lookFor(id, () => Imports.lookInto(id));

/** What asks for the rules that come with the app. */
export const SHIPPED = "shipped";
export const isShipped = () => importOwner() === SHIPPED;

/** Shows what of the rules that come with the app is not there, or not any more. */
export const lookAtShipped = () => lookFor(SHIPPED, () => Imports.lookAtShipped());

async function lookFor(owner: string | null, action: () => Promise<ImportReport>) {
  if (importing()) return;
  setReport(null);
  setImportOwner(owner);
  setTakesRest(true);
  await run("look", action);
}

/** Whether the sets need the kernel to be downloaded. The first ones wait for the nodes that come along. */
export const needsKernel = () =>
  !isImported() &&
  !isShipped() &&
  !!report()?.sets.length &&
  !isRunning() &&
  subscriptions().some((s) => s.enabled && s.nodes.some((n) => !n.issue));

/** Whether there is anything to add. */
export const hasNews = () => {
  const r = report();
  return !!r && (!isShipped() || r.rules + r.groups.length + r.sets.length > 0 || r.reorders);
};

/** Adds what is shown. */
export async function addImport() {
  const done = await run("add", () => Imports.add(takesRest() && !!report()?.rest));
  if (!done) return;
  await reloadAll();
}

export function closeImport() {
  if (importing()) return;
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
    ["node", r.nodes],
    ["subscription", r.subscriptions.length],
    ["policyGroup", r.groups.length],
    ["ruleSet", r.sets.length],
    ["rule", r.rules],
  ] as const;
  const some = counts.filter(([, count]) => count > 0).map(([noun, count]) => counted(noun, count));
  return listed(some) || t("imports.nothingNew");
}
