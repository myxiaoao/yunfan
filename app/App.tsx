// The app: a tray icon, and a window that exists only while it is shown.
import { effect, mount, signal } from "nsh";
import { Application, Tray, Window } from "nsh/desktop";
import { Kernel } from "app-native";
import { delayText } from "./src/format";
import { groups, keepFresh, select, status, statusText, toggle } from "./src/kernel";
import { Main } from "./src/Main";
import { open } from "./src/settings";
import { keepUpdated, load } from "./src/subscriptions";
import icon from "./tray.svg";

function App() {
  const shown = signal(false);
  const show = () => shown.set(true);

  Application.on("reopen", show);
  Application.on("quit", () => Kernel.terminate());
  effect(() => {
    Tray.set({
      icon,
      tooltip: `云帆 · ${statusText()}`,
      menu: [
        { label: "显示窗口", onSelect: show },
        { label: status().kind === "running" ? "停止内核" : "启动内核", onSelect: toggle },
        { label: "切换节点", disabled: !groups().length, submenu: groupMenus() },
        { type: "separator" },
        { label: "退出云帆", onSelect: () => Application.quit() },
      ],
    });
  });
  void load().catch(() => {});
  void open();
  keepFresh(shown);
  keepUpdated();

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

function groupMenus() {
  return groups()
    .filter((g) => g.selectable)
    .map((g) => ({
      label: g.name,
      submenu: g.members.map((m) => ({
        label: m.delay == null ? m.name : `${m.name}  ${delayText(m.delay)}`,
        checked: m.name === g.now,
        onSelect: () => select(g.name, m.name),
      })),
    }));
}

mount(App);
