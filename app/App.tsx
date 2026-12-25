// The app: a tray icon, and a window that exists only while it is shown.
import { computed, effect, mount, Notifications, signal } from "nsh";
import { Application, Menu, Tray, Window } from "nsh/desktop";
import { Kernel } from "app-native";
import { rate } from "./src/format";
import { isRunning, snapshot } from "./src/kernel";
import { Main } from "./src/Main";
import { applicationMenu, proxyMenu, RESTART_APP } from "./src/menus";
import { openNews, page } from "./src/navigation";
import { kept } from "./src/relaunch";
import { settings } from "./src/settings";
import { start } from "./src/start";
import { statusText, trayLine } from "./src/status";
import { needsSetup } from "./src/steps";
import { keepUpdated } from "./src/subscriptions";
import { TITLE_BAR } from "./src/ui/title-bar";
import { keepChecking } from "./src/updates";
import icon from "./tray.svg";
import iconOff from "./tray-off.svg";

/** Setting the tray makes its menu's items again, which closes an open submenu: the speed stands
 * still for as long as a choice may take. */
const MENU_HOLD_MS = 30_000;

function App() {
  const shown = signal(false);
  /** Opens the window, or brings the open one to the front: it may be behind those of other apps. */
  const show = () => {
    shown.set(true);
    // A window that only opens now is there after this turn. Without `focus` macOS may leave it behind
    // the app in front, as the click was in the menu bar.
    setTimeout(() => Window.get("main")?.focus());
  };

  Application.on("reopen", show);
  Notifications.on("press", ({ id }) => {
    openNews(id);
    show();
  });
  // There is no icon in the Dock: a new user would see nothing at all.
  void needsSetup().then(
    (needs) => needs && show(),
    () => {},
  );
  void kept().then((before) => before?.window && show());
  Application.on("quit", () => Kernel.terminate());
  const speedShown = () => settings().traySpeed && isRunning();
  let heldUntil = 0;
  const speed = computed((before: string | undefined) => {
    const text = speedShown() ? `↓${rate(snapshot().downloadRate)} ↑${rate(snapshot().uploadRate)}` : "";
    return before && text && Date.now() <= heldUntil ? before : text;
  });
  effect(() => {
    Tray.set({
      // The shape tells, as macOS draws both in the color of the menu bar.
      icon: isRunning() ? icon : iconOff,
      title: speed() ? [{ text: speed() }] : [],
      onMenuOpen: speedShown() ? () => (heldUntil = Date.now() + MENU_HOLD_MS) : undefined,
      tooltip: `云帆 · ${statusText()}`,
      menu: [
        { label: trayLine(), disabled: true },
        { label: "显示窗口", onSelect: show },
        ...proxyMenu(show),
        { type: "separator" },
        RESTART_APP,
        { role: "quit", label: "退出云帆" },
      ],
    });
  });
  effect(() => Menu.setApplicationMenu(applicationMenu(show)));
  start(() => (shown() ? page() : null));
  keepUpdated();
  keepChecking();

  return (
    <Window
      id="main"
      title="云帆"
      defaultSize={{ width: 1080, height: 700 }}
      minSize={{ width: 760, height: 440 }}
      titleBar={TITLE_BAR}
      backdrop="sidebar"
      restoreBounds
      open={shown()}
      onOpenChange={(e) => shown.set(e.open)}
    >
      <Main />
    </Window>
  );
}

mount(App);
