// Menus the tray, the menu bar and the window share.
import type { MenuItem } from "nsh/desktop";
import type { Group } from "app-native";
import { delayText } from "./format";
import { alikeGroups, shortList } from "./groups";
import { groups, mode, modeLabel, MODES, select, setMode, status, toggle } from "./kernel";
import { openPage, page, PAGES } from "./navigation";
import { changing, setSystemProxy, setTun, settings } from "./settings";

const isRunning = () => status().kind === "running";

export function modeMenu(): MenuItem[] {
  return [
    ...MODES.map((m) => ({ label: m.label, checked: m.mode === mode(), onSelect: () => void setMode(m.mode) })),
    { type: "separator" },
    { label: "切换后现有连接会断开", disabled: true },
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
        label: m.delay == null ? m.name : `${m.name}  ${delayText(m.delay)}`,
        checked: m.name === g.now,
        onSelect: () => void select(g.name, m.name),
      })),
      ...(left ? [{ type: "separator" as const }, { label: `其余 ${left} 个在窗口中选择`, disabled: true }] : []),
    ],
  };
}

/** The groups there is something to choose in, and the others behind one item. */
function groupMenus(): MenuItem[] {
  const alike = alikeGroups();
  const own = groups().filter((g) => g.selectable && !alike.includes(g));
  const others = alike.length
    ? [{ type: "separator" as const }, { label: "使用默认线路的策略组", submenu: alike.map(groupMenu) }]
    : [];
  return [...own.map(groupMenu), ...others];
}

/** All that is done with the proxy without the window. */
export function proxyMenu(): MenuItem[] {
  return [
    { label: isRunning() ? "停止内核" : "启动内核", disabled: status().kind === "starting", onSelect: toggle },
    { label: `模式：${modeLabel()}`, disabled: !isRunning(), submenu: modeMenu() },
    { label: "切换节点", disabled: !groups().length, submenu: groupMenus() },
    { type: "separator" },
    { label: "TUN 模式", checked: settings().tun, disabled: changing(), onSelect: () => void setTun(!settings().tun) },
    {
      label: "系统代理",
      checked: settings().systemProxy,
      disabled: changing(),
      onSelect: () => void setSystemProxy(!settings().systemProxy),
    },
  ];
}

/** The menu bar, which shows while the window has the keyboard. The system adds Edit and Window. */
export function applicationMenu(show: () => void): MenuItem[] {
  const go = (next: (typeof PAGES)[number]["value"]) => {
    show();
    openPage(next);
  };
  return [
    {
      label: "云帆",
      submenu: [
        { role: "about" },
        { type: "separator" },
        { label: "设置…", shortcut: "mod+,", onSelect: () => go("settings") },
        { type: "separator" },
        { role: "hide" },
        { role: "hideOthers" },
        { role: "showAll" },
        { type: "separator" },
        { role: "quit" },
      ],
    },
    {
      label: "显示",
      submenu: PAGES.map((p, i) => ({
        label: p.label,
        shortcut: `mod+${i + 1}`,
        checked: page() === p.value,
        onSelect: () => go(p.value),
      })),
    },
    { label: "代理", submenu: proxyMenu() },
  ];
}
