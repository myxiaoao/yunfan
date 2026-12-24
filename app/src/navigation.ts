// Which page the window shows.
import { openRules } from "./rules";
import { read } from "./settings";
import { state } from "./state";

export type Page = "nodes" | "connections" | "rules" | "subscriptions" | "logs" | "settings";

export const PAGES: { value: Page; label: string }[] = [
  { value: "nodes", label: "节点" },
  { value: "connections", label: "连接" },
  { value: "rules", label: "规则" },
  { value: "subscriptions", label: "订阅" },
  { value: "logs", label: "日志" },
  { value: "settings", label: "设置" },
];

const [page, setPage] = state<Page>("nodes");
export { page };

/** Shows a page, with what may have changed outside the app read again. */
export function openPage(next: Page) {
  if (next === "rules" || next === "connections") openRules();
  if (next === "settings") void read().catch(() => {});
  setPage(next);
}
