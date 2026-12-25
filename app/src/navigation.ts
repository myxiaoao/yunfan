// Which page the window shows.
import { openRules } from "./rules";
import { read } from "./settings";
import { state } from "./state";
import type { IconName } from "./ui/icon";

export type Page = "nodes" | "connections" | "rules" | "subscriptions" | "logs" | "settings";

/** In their order: where the traffic goes, what became of it, and the settings. `apart` is one that begins
 * another of these kinds. */
export const PAGES: { value: Page; label: string; icon: IconName; apart?: boolean }[] = [
  { value: "nodes", label: "节点", icon: "server" },
  { value: "subscriptions", label: "订阅", icon: "rss" },
  { value: "rules", label: "规则", icon: "route" },
  { value: "connections", label: "连接", icon: "arrowLeftRight", apart: true },
  { value: "logs", label: "日志", icon: "scrollText" },
  { value: "settings", label: "设置", icon: "settings", apart: true },
];

const [page, setPage] = state<Page>("nodes");
/** What the rules page shows: the rules, their groups, the programs with their own, or the lists rules
 * name. */
export type RulesView = "rules" | "groups" | "programs" | "sets";
const [rulesView, setRulesView] = state<RulesView>("rules");
/** The kinds of settings. */
export type SettingsSection = "network" | "sharing" | "nodes" | "general" | "kernel";
const [settingsSection, setSettingsSection] = state<SettingsSection>("network");
/** Whether the subscriptions page shows the form for a new one. */
const [isAdding, setAdding] = state(false);
/** Whether the window lists the keys it knows. */
const [shortcutsShown, setShortcutsShown] = state(false);
export {
  isAdding,
  page,
  rulesView,
  setAdding,
  setRulesView,
  setSettingsSection,
  setShortcutsShown,
  settingsSection,
  shortcutsShown,
};

/** Shows a page, with what may have changed outside the app read again. */
export function openPage(next: Page) {
  if (next === "rules" || next === "connections") openRules();
  if (next === "settings") void read().catch(() => {});
  setPage(next);
}

/** Shows one kind of settings: a notice that sends people there is to end where the setting is. */
export function openSettings(section: SettingsSection) {
  setSettingsSection(section);
  openPage("settings");
}

/** Shows the form for a new subscription. */
export function addSubscription() {
  setAdding(true);
  openPage("subscriptions");
}

/** Shows what a notification was about, by its id. */
export function openNews(id: string) {
  if (id.startsWith("subscription-")) return openPage("subscriptions");
  if (id === "kernel-update") return openSettings("kernel");
  if (id === "app-update") return openSettings("general");
  if (id === "settings") return openSettings("network");
  if (id === "rule-sets") {
    setRulesView("sets");
    return openPage("rules");
  }
  openPage("nodes");
}
