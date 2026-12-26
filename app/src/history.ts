// How the nodes did in their last tests.
import { Kernel } from "app-native";
import { t } from "./i18n";
import { state } from "./state";

const [history, setHistory] = state<Map<string, number[]>>(new Map());

export async function loadHistory() {
  setHistory(new Map((await Kernel.history()).map((h) => [h.node, h.delays])));
}

/** Milliseconds, oldest first; 0 where there was no answer. One alone says no more than the delay beside it. */
export function testsOf(node: string): number[] {
  const all = history().get(node) ?? [];
  return all.length > 1 ? all : [];
}

export function testsInWords(tests: number[]): string {
  const answers = tests.filter((ms) => ms > 0);
  const average = answers.length ? Math.round(answers.reduce((sum, ms) => sum + ms, 0) / answers.length) : 0;
  const missed = tests.length - answers.length;
  return [
    t("nodes.lastTests", { count: tests.length }),
    average ? t("nodes.average", { delay: average }) : "",
    missed ? t("nodes.missed", { count: missed }) : "",
  ]
    .filter((part) => part !== "")
    .join(t("common.comma"));
}
