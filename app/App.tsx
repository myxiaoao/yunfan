// The app: a tray icon, and a window that exists only while it is shown.
import { effect, mount, Notifications, signal, UrlScheme } from "nsh";
import { Application, Menu, Tray, Window } from "nsh/desktop";
import { Kernel, MenuBar } from "app-native";
import { shortRate } from "./src/format";
import { t } from "./src/i18n";
import { keepListening } from "./src/global-keys";
import { isRunning, snapshot } from "./src/kernel";
import { Main } from "./src/Main";
import { applicationMenu, askToQuit, proxyMenu, restartItem } from "./src/menus";
import { showTailnet } from "./src/connection-view";
import { openNews, page } from "./src/navigation";
import { kept } from "./src/relaunch";
import { settings } from "./src/settings";
import { start } from "./src/start";
import { statusText, trayLine } from "./src/status";
import { needsSetup } from "./src/steps";
import { keepUpdated } from "./src/subscriptions";
import { takeLink } from "./src/SubscriptionsPage";
import { answerPort, FILES, showFiles } from "./src/tailscale";
import { TITLE_BAR } from "./src/ui/title-bar";
import { keepChecking, settle, settleAtQuit } from "./src/updates";
import icon from "./tray-off.svg";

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
  Notifications.on("press", async ({ id, action }) => {
    if (id === FILES) return void showFiles();
    if (!(await answerPort(id, action))) return;
    if (id === "tailnet-new") showTailnet();
    else openNews(id);
    show();
  });
  UrlScheme.on("open", ({ url }) => {
    takeLink(url);
    show();
  });
  // There is no icon in the Dock: a new user would see nothing at all.
  void needsSetup().then(
    (needs) => needs && show(),
    // What cannot be read is told there.
    show,
  );
  void kept().then((before) => before?.window && show());
  Application.on("quit", async () => void (await Promise.all([settleAtQuit(), Kernel.terminate()])));
  Application.on("quitRequest", askToQuit);
  effect(() => {
    Tray.set({
      // Always this one: with another NSH would take away what is drawn in its place below.
      icon,
      tooltip: t("app.tooltip", { status: statusText() }),
      menu: [
        { label: trayLine(), disabled: true },
        { label: t("app.show"), onSelect: show },
        ...proxyMenu(show),
        { type: "separator" },
        restartItem(),
        { label: t("app.quit"), onSelect: () => Application.quit() },
      ],
    });
  });
  // Not with the tray above: setting that makes its menu's items again, which closes an open submenu.
  // Each state is told here too, or a speed that comes a moment late would stay with a stopped kernel.
  effect(() => {
    const speed = isRunning() && settings().traySpeed ? snapshot() : null;
    const [up, down] = speed ? [shortRate(speed.uploadRate), shortRate(speed.downloadRate)] : ["", ""];
    // The shape tells whether it runs, as macOS draws all of it in the color of the menu bar.
    MenuBar.show(isRunning(), up, down).catch(() => {});
  });
  effect(() => Menu.setApplicationMenu(applicationMenu(show)));
  keepListening(show);
  start(() => (shown() ? page() : null));
  keepUpdated();
  keepChecking();
  settle();

  return (
    <Window
      id="main"
      title={t("app.name")}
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

// A second one, as from another copy of the app, would end the kernel of the first.
void Kernel.isOnly()
  // What cannot be told is no reason not to open.
  .catch(() => true)
  .then((isOnly) => (isOnly ? mount(App) : Application.quit()));
