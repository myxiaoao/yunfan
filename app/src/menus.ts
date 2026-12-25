// Menus the tray, the menu bar and the window share.
import { appInfo, Clipboard, openUrl } from "nsh";
import { Application, focusedWindow, type MenuItem } from "nsh/desktop";
import type { Group } from "app-native";
import { delayText } from "./format";
import { alikeGroups, shortList } from "./groups";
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
import { openPage, page, PAGES, setShortcutsShown } from "./navigation";
import { restartApp } from "./relaunch";
import { APPEARANCES, changing, setAppearance, setSystemProxy, setTun, settings } from "./settings";
import { confirm } from "./ui/dialog";
import { finder } from "./ui/keys";
import { installed, isMissing } from "./updates";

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
        label: m.delay == null ? targetName(m.name) : `${targetName(m.name)}  ${delayText(m.delay)}`,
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

/** Lets a terminal use the proxy, which goes by these and not by the system's setting. */
export function terminalCommand(port: number, user = "") {
  // The window does not know the password, so the user puts it in.
  const at = `${user ? `${user}:密码@` : ""}127.0.0.1:${port}`;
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
      ? { label: "下载内核…", onSelect: download }
      : { label: isRunning() ? "停止内核" : "启动内核", disabled: isChanging(), onSelect: toggle },
    { label: "重启内核", disabled: !isRunning() || isChanging(), onSelect: () => void restart() },
    { label: `模式：${modeLabel()}`, disabled: !isRunning(), submenu: modeMenu() },
    { label: "切换节点", disabled: !groups().length, submenu: groupMenus() },
    { type: "separator" },
    {
      label: "TUN 模式",
      checked: settings().tun,
      disabled: changing() || isMissing(),
      onSelect: () => void setTun(!settings().tun),
    },
    {
      label: "系统代理",
      checked: settings().systemProxy,
      disabled: changing(),
      onSelect: () => void setSystemProxy(!settings().systemProxy),
    },
    { type: "separator" },
    { label: "检查网络…", disabled: !isRunning(), onSelect: check },
    {
      label: "复制终端代理命令",
      disabled: !settings().port,
      onSelect: () => void Clipboard.writeText(terminalCommand(settings().port ?? 0)),
    },
  ];
}

export const RESTART_APP: MenuItem = { label: "重启云帆", onSelect: () => void restartApp() };

/** Asks before ⌘Q, which is next to ⌘W, stops the proxy with the app. */
export async function askToQuit() {
  // From elsewhere, as the tray, nobody hits it by accident, and there is no window to ask in.
  if (status().kind === "stopped" || !focusedWindow()) return Application.quit();
  const goOn = await confirm({
    title: "退出云帆？",
    description: "代理会停止，软件将直接上网。只想关掉窗口，请按 ⌘W，代理会继续运行。",
    action: "退出",
  });
  if (goOn) Application.quit();
  else Application.cancelQuitRequest();
}

const PROJECT = "https://github.com/myxiaoao/yunfan";

/** Opens a new report with the versions in it. What else to add is for the user to decide. */
export function reportIssue() {
  const about = `云帆 ${appInfo().version}，sing-box ${installed() || "未安装"}\n\n发生了什么：\n\n怎样重现：\n`;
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
  return [
    {
      label: "云帆",
      submenu: [
        { role: "about", label: "关于云帆" },
        { type: "separator" },
        { label: "设置…", shortcut: "mod+,", onSelect: () => go("settings") },
        { type: "separator" },
        { role: "hide", label: "隐藏云帆" },
        { role: "hideOthers", label: "隐藏其他" },
        { role: "showAll", label: "全部显示" },
        { type: "separator" },
        RESTART_APP,
        { role: "quit", label: "退出云帆" },
      ],
    },
    {
      label: "编辑",
      submenu: [
        { role: "undo", label: "撤销" },
        { role: "redo", label: "重做" },
        { type: "separator" },
        { role: "cut", label: "剪切" },
        { role: "copy", label: "拷贝" },
        { role: "paste", label: "粘贴" },
        { role: "selectAll", label: "全选" },
        { type: "separator" },
        { label: "查找", shortcut: "mod+f", disabled: !finder(), onSelect: () => finder()?.find() },
      ],
    },
    {
      label: "显示",
      submenu: [
        {
          label: "外观",
          submenu: APPEARANCES.map((a) => ({
            label: a.label,
            checked: a.value === settings().appearance,
            disabled: changing(),
            onSelect: () => void setAppearance(a.value),
          })),
        },
        { type: "separator" },
        { role: "toggleFullScreen", label: "进入全屏幕" },
      ],
    },
    {
      label: "前往",
      submenu: PAGES.map((p, i) => ({
        label: p.label,
        shortcut: `mod+${i + 1}`,
        checked: page() === p.value,
        onSelect: () => go(p.value),
      })),
    },
    { label: "代理", submenu: proxyMenu(show) },
    {
      label: "窗口",
      submenu: [
        { role: "minimize", label: "最小化" },
        { role: "zoom", label: "缩放" },
        { type: "separator" },
        { role: "close", label: "关闭窗口" },
      ],
    },
    {
      label: "帮助",
      submenu: [
        { label: "键盘快捷键…", onSelect: showShortcuts },
        { label: "查看日志", onSelect: () => go("logs") },
        { type: "separator" },
        { label: "使用指南", onSelect: () => void openUrl(`${PROJECT}/blob/main/docs/guide.md`) },
        { label: "报告问题…", onSelect: reportIssue },
      ],
    },
  ];
}
