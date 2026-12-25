// Which page the window shows.
import { openRules } from "./rules";
import { read } from "./settings";
import { state } from "./state";
import type { IconName } from "./ui/icon";

export type Page = "nodes" | "connections" | "rules" | "subscriptions" | "logs" | "settings";

export const PAGES: { value: Page; label: string; icon: IconName }[] = [
  { value: "nodes", label: "节点", icon: "server" },
  { value: "connections", label: "连接", icon: "arrowLeftRight" },
  { value: "rules", label: "规则", icon: "route" },
  { value: "subscriptions", label: "订阅", icon: "rss" },
  { value: "logs", label: "日志", icon: "scrollText" },
  { value: "settings", label: "设置", icon: "settings" },
];

const [page, setPage] = state<Page>("nodes");
/** What the rules page shows: the rules, the programs with their own, or the lists rules name. */
export type RulesView = "rules" | "programs" | "sets";
const [rulesView, setRulesView] = state<RulesView>("rules");
/** The kinds of settings. */
export type SettingsSection = "network" | "sharing" | "nodes" | "general" | "kernel";
const [settingsSection, setSettingsSection] = state<SettingsSection>("network");
/** Whether the window lists the keys it knows. */
const [shortcutsShown, setShortcutsShown] = state(false);
export { page, rulesView, setRulesView, setSettingsSection, setShortcutsShown, settingsSection, shortcutsShown };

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
