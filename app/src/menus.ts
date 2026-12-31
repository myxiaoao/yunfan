// Menus the tray, the menu bar and the window share.
import { appInfo, Clipboard, openUrl } from "nsh";
import { Application, focusedWindow, type MenuItem } from "nsh/desktop";
import type { Group } from "app-native";
import { delayText, versionText } from "./format";
import { alikeGroups, shortList } from "./groups";
import { t } from "./i18n";
import {
  groups,
  isRunning,
  mode,
  modeLabel,
  MODES,
  restart,
  restarting,
  select,
  setMode,
  status,
  toggle,
} from "./kernel";
import { targetName } from "./names";
import { checkNetwork } from "./network";
import { openPage, page, PAGES, setReportShown, setShortcutsShown } from "./navigation";
import { restartApp } from "./relaunch";
import { flipSidebar, hasRoom, isCompact } from "./side";
import { APPEARANCES, changing, setAppearance, setSystemProxy, setTun, settings } from "./settings";
import { confirm } from "./ui/dialog";
import { finder } from "./ui/keys";
import { installed, isMissing } from "./updates";

export function modeMenu(): MenuItem[] {
  return [
    ...MODES.map((m) => ({ label: m.label, checked: m.mode === mode(), onSelect: () => void setMode(m.mode) })),
    { type: "separator" },
    { label: t("menus.closes"), disabled: true },
  ];
}

/** The members a menu can hold and still be read. */
const MAX_IN_MENU = 20;

function groupMenu(g: Group): MenuItem {
  const members = shortList(g, MAX_IN_MENU);
  const left = g.members.length - members.length;
  return {
    label: g.name,
    submenu: [
      ...members.map((m) => ({
        label: m.delay == null ? targetName(m.name) : `${targetName(m.name)}  ${delayText(m.delay)}`,
        checked: m.name === g.now,
        onSelect: () => void select(g.name, m.name),
      })),
      ...(left ? [{ type: "separator" as const }, { label: t("menus.more", { count: left }), disabled: true }] : []),
    ],
  };
}

/** The groups there is something to choose in, and the others behind one item. */
function groupMenus(): MenuItem[] {
  const alike = alikeGroups();
  const own = groups().filter((g) => g.selectable && !alike.includes(g));
  const others = alike.length
    ? [{ type: "separator" as const }, { label: t("menus.alike"), submenu: alike.map(groupMenu) }]
    : [];
  return [...own.map(groupMenu), ...others];
}

/** Lets a terminal use the proxy, which goes by these and not by the system's setting. */
export function terminalCommand(port: number, user = "") {
  // The window does not know the password, so the user puts it in.
  const at = `${user ? t("menus.passwordIn", { user }) : ""}127.0.0.1:${port}`;
  const own = "localhost,127.0.0.1,::1,.local,10.0.0.0/8,172.16.0.0/12,192.168.0.0/16";
  return `export https_proxy=http://${at} http_proxy=http://${at} all_proxy=socks5://${at} no_proxy=${own}`;
}

/** All that is done with the proxy without a page. `show` opens the window. */
export function proxyMenu(show: () => void): MenuItem[] {
  const check = () => {
    show();
    void checkNetwork();
  };
  const isChanging = () => status().kind === "starting" || restarting();
  const download = () => {
    openPage("nodes");
    show();
  };
  return [
    isMissing()
      ? { label: t("menus.download"), onSelect: download }
      : { label: isRunning() ? t("menus.stop") : t("menus.start"), disabled: isChanging(), onSelect: toggle },
    { label: t("menus.restart"), disabled: !isRunning() || isChanging(), onSelect: () => void restart() },
    { label: t("menus.mode", { mode: modeLabel() }), disabled: !isRunning(), submenu: modeMenu() },
    { label: t("menus.switchNode"), disabled: !groups().length, submenu: groupMenus() },
    { type: "separator" },
    {
      label: t("menus.tun"),
      checked: settings().tun,
      disabled: changing() || isMissing(),
      onSelect: () => void setTun(!settings().tun),
    },
    {
      label: t("menus.systemProxy"),
      checked: settings().systemProxy,
      disabled: changing(),
      onSelect: () => void setSystemProxy(!settings().systemProxy),
    },
    { type: "separator" },
    { label: t("menus.checkNetwork"), disabled: !isRunning(), onSelect: check },
    {
      label: t("menus.copyCommand"),
      disabled: !settings().port,
      onSelect: () => void Clipboard.writeText(terminalCommand(settings().port ?? 0)),
    },
  ];
}

export const restartItem = (): MenuItem => ({ label: t("menus.restartApp"), onSelect: () => void restartApp() });

/** Asks before ⌘Q, which is next to ⌘W, stops the proxy with the app. */
export async function askToQuit() {
  // From elsewhere, as the tray, nobody hits it by accident, and there is no window to ask in.
  if (["stopped", "failed"].includes(status().kind) || !focusedWindow()) return Application.quit();
  const goOn = await confirm({
    title: t("menus.askQuit"),
    description: t("menus.askQuitDetail"),
    action: t("menus.quitNow"),
  });
  if (goOn) Application.quit();
  else Application.cancelQuitRequest();
}

const PROJECT = "https://github.com/myxiaoao/yunfan";

/** Opens a new report with the versions in it. What else to add is for the user to decide. */
export function reportIssue() {
  const kernel = versionText(installed()) || t("menus.notInstalled");
  const about = t("menus.report", { version: versionText(appInfo().version), kernel });
  void openUrl(`${PROJECT}/issues/new?body=${encodeURIComponent(about)}`);
}

/** The menu bar, which shows while the window has the keyboard. It has every command and key of the
 * window, so it is where people find them. */
export function applicationMenu(show: () => void): MenuItem[] {
  const go = (next: (typeof PAGES)[number]["value"]) => {
    show();
    openPage(next);
  };
  const showShortcuts = () => {
    show();
    setShortcutsShown(true);
  };
  const showReport = () => {
    show();
    setReportShown(true);
  };
  return [
    {
      label: t("menus.app"),
      submenu: [
        { role: "about", label: t("menus.about") },
        { type: "separator" },
        { label: t("menus.settings"), shortcut: "mod+,", onSelect: () => go("settings") },
        { type: "separator" },
        { role: "hide", label: t("menus.hide") },
        { role: "hideOthers", label: t("menus.hideOthers") },
        { role: "showAll", label: t("menus.showAll") },
        { type: "separator" },
        restartItem(),
        { role: "quit", label: t("menus.quit") },
      ],
    },
    {
      label: t("menus.edit"),
      submenu: [
        { role: "undo", label: t("common.undo") },
        { role: "redo", label: t("menus.redo") },
        { type: "separator" },
        { role: "cut", label: t("menus.cut") },
        { role: "copy", label: t("menus.copy") },
        { role: "paste", label: t("menus.paste") },
        { role: "selectAll", label: t("menus.selectAll") },
        { type: "separator" },
        { label: t("menus.find"), shortcut: "mod+f", disabled: !finder(), onSelect: () => finder()?.find() },
      ],
    },
    {
      label: t("menus.view"),
      submenu: [
        {
          label: t("menus.appearance"),
          submenu: APPEARANCES.map((a) => ({
            label: a.label,
            checked: a.value === settings().appearance,
            disabled: changing(),
            onSelect: () => void setAppearance(a.value),
          })),
        },
        { type: "separator" },
        {
          label: isCompact() ? t("sidebar.unfold") : t("sidebar.fold"),
          shortcut: "ctrl+mod+s",
          disabled: !hasRoom(),
          onSelect: flipSidebar,
        },
        { role: "toggleFullScreen", label: t("menus.fullScreen") },
      ],
    },
    {
      label: t("menus.go"),
      submenu: PAGES.map((p, i) => ({
        label: p.label,
        shortcut: `mod+${i + 1}`,
        checked: page() === p.value,
        onSelect: () => go(p.value),
      })),
    },
    { label: t("menus.proxy"), submenu: proxyMenu(show) },
    {
      label: t("menus.window"),
      submenu: [
        { role: "minimize", label: t("menus.minimize") },
        { role: "zoom", label: t("menus.zoom") },
        { type: "separator" },
        { role: "close", label: t("menus.closeWindow") },
      ],
    },
    {
      label: t("menus.help"),
      submenu: [
        { label: t("menus.shortcuts"), onSelect: showShortcuts },
        { label: t("menus.log"), onSelect: () => go("logs") },
        { type: "separator" },
        { label: t("menus.guide"), onSelect: () => void openUrl(`${PROJECT}/blob/main/docs/${t("menus.guideFile")}`) },
        { label: t("menus.reportIssue"), onSelect: reportIssue },
        { label: t("menus.diagnosis"), onSelect: showReport },
      ],
    },
  ];
}
