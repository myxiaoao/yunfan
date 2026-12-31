// Which page the window shows.
import type { ViewRef } from "nsh";
import { loadExits } from "./exits";
import { t, type TranslationKey } from "./i18n";
import { openRules } from "./rules";
import { read } from "./settings";
import { state } from "./state";
import type { IconName } from "./ui/icon";

export type Page = "overview" | "nodes" | "connections" | "rules" | "subscriptions" | "logs" | "settings";

/** In their order: how it stands, what says where the traffic goes, what became of it, and the settings. */
export const PAGES: { value: Page; label: string; icon: IconName }[] = [
  {
    value: "overview",
    get label() {
      return t("page.overview");
    },
    icon: "compass",
  },
  {
    value: "nodes",
    get label() {
      return t("page.nodes");
    },
    icon: "anchor",
  },
  {
    value: "subscriptions",
    get label() {
      return t("page.subscriptions");
    },
    icon: "rss",
  },
  {
    value: "rules",
    get label() {
      return t("page.rules");
    },
    icon: "route",
  },
  {
    value: "connections",
    get label() {
      return t("page.connections");
    },
    icon: "arrowLeftRight",
  },
  {
    value: "logs",
    get label() {
      return t("page.logs");
    },
    icon: "scrollText",
  },
  {
    value: "settings",
    get label() {
      return t("page.settings");
    },
    icon: "shipWheel",
  },
];

const [page, setPage] = state<Page>("overview");
/** What the rules page shows: the rules, their groups, the programs with their own, or the lists rules
 * name. */
export type RulesView = "rules" | "groups" | "programs" | "sets";
const [rulesView, setRulesView] = state<RulesView>("rules");
/** The kinds of settings. */
export type SettingsSection = "network" | "tailscale" | "sharing" | "kernel" | "general" | "tools";
const [settingsSection, setSettingsSection] = state<SettingsSection>("network");
/** What is looked for among the settings; the kinds do not matter while it is not empty. */
const [settingsSearch, setSettingsSearch] = state("");
/** The groups of settings in the page by what their titles are, to scroll to one. */
export const settingsGroups = new Map<TranslationKey, ViewRef>();
/** Whether the subscriptions page shows the form for a new one. */
const [isAdding, setAdding] = state(false);
/** Whether the window lists the keys it knows. */
const [shortcutsShown, setShortcutsShown] = state(false);
/** Whether the window shows what a report of a problem can have in it. */
const [reportShown, setReportShown] = state(false);
export {
  isAdding,
  page,
  reportShown,
  rulesView,
  setAdding,
  setReportShown,
  setRulesView,
  setSettingsSearch,
  setSettingsSection,
  setShortcutsShown,
  settingsSearch,
  settingsSection,
  shortcutsShown,
};

/** Shows a page, with what may have changed outside the app read again. */
export function openPage(next: Page) {
  if (next === "rules" || next === "connections") openRules();
  // Another program may have had them looked at.
  if (next === "nodes") void loadExits().catch(() => {});
  if (next === "settings") void read().catch(() => {});
  setPage(next);
}

/** Shows one kind of settings, and in it the group of this title: a notice that sends people there is to
 * end where the setting is. */
export function openSettings(section: SettingsSection, group?: TranslationKey) {
  setSettingsSearch("");
  setSettingsSection(section);
  openPage("settings");
  // The page may just have come.
  if (group) setTimeout(() => settingsGroups.get(group)?.reveal());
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
  if (id === "app-update") return openSettings("general", "settingsPage.about");
  if (id === "webdav") return openSettings("tools", "settingsPage.data");
  if (id === "settings") return openSettings("network");
  if (id === "gateway") return openSettings("sharing", "lanGroup.title");
  if (id.startsWith("tailscale")) return openSettings("tailscale");
  if (id === "rule-sets") {
    setRulesView("sets");
    return openPage("rules");
  }
  openPage("nodes");
}
