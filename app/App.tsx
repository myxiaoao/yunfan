// The app: a tray icon, and a window that exists only while it is shown.
import { effect, mount, Notifications, signal } from "nsh";
import { Application, Tray, Window } from "nsh/desktop";
import { Kernel } from "app-native";
import { rate } from "./src/format";
import { keepHealthy } from "./src/health";
import { groups, keepFresh, modeLabel, snapshot, status, statusText, toggle } from "./src/kernel";
import { Main } from "./src/Main";
import { groupMenus, modeMenu } from "./src/menus";
import { changing, open, setSystemProxy, setTun, settings } from "./src/settings";
import { keepUpdated, load } from "./src/subscriptions";
import { keepChecking } from "./src/updates";
import icon from "./tray.svg";

/** Setting the tray makes its menu's items again, which closes an open submenu: the speed stands
 * still for as long as a choice may take. */
const MENU_HOLD_MS = 30_000;

function App() {
  const shown = signal(false);
  const show = () => shown.set(true);

  Application.on("reopen", show);
  Notifications.on("press", show);
  Application.on("quit", () => Kernel.terminate());
  const isRunning = () => status().kind === "running";
  const speedShown = () => settings().traySpeed && isRunning();
  const speed = signal("");
  let heldUntil = 0;
  effect(() => {
    const text = speedShown() ? `↓${rate(snapshot().downloadRate)} ↑${rate(snapshot().uploadRate)}` : "";
    if (!text || Date.now() > heldUntil) speed.set(text);
  });
  effect(() => {
    Tray.set({
      icon,
      title: speed() ? [{ text: speed() }] : [],
      onMenuOpen: speedShown() ? () => (heldUntil = Date.now() + MENU_HOLD_MS) : undefined,
      tooltip: `云帆 · ${statusText()}`,
      menu: [
        { label: "显示窗口", onSelect: show },
        { label: isRunning() ? "停止内核" : "启动内核", onSelect: toggle },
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
        { type: "separator" },
        { label: "退出云帆", onSelect: () => Application.quit() },
      ],
    });
  });
  void load().catch(() => {});
  void open();
  keepFresh(shown);
  keepHealthy();
  keepUpdated();
  keepChecking();

  return (
    <Window
      id="main"
      title="云帆"
      defaultSize={{ width: 960, height: 640 }}
      minSize={{ width: 760, height: 420 }}
      restoreBounds
      open={shown()}
      onOpenChange={(e) => shown.set(e.open)}
    >
      <Main />
    </Window>
  );
}

mount(App);
