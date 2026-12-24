// Menus the tray and the window share.
import type { MenuItem } from "nsh/desktop";
import { delayText } from "./format";
import { groups, mode, MODES, select, setMode } from "./kernel";

export function modeMenu(): MenuItem[] {
  return MODES.map((m) => ({ label: m.label, checked: m.mode === mode(), onSelect: () => void setMode(m.mode) }));
}

export function groupMenus(): MenuItem[] {
  return groups()
    .filter((g) => g.selectable)
    .map((g) => ({
      label: g.name,
      submenu: g.members.map((m) => ({
        label: m.delay == null ? m.name : `${m.name}  ${delayText(m.delay)}`,
        checked: m.name === g.now,
        onSelect: () => void select(g.name, m.name),
      })),
    }));
}
