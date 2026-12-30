// What the app does while it runs, whether its window shows or not.
import { keepAnswering } from "./agent";
import { loadExits } from "./exits";
import { keepLookingAtGateway } from "./gateway";
import { keepHealthy } from "./health";
import { keepFresh } from "./kernel";
import { rulesView, type Page } from "./navigation";
import { keepReminding } from "./reminders";
import { keepRuleSets } from "./rule-sets";
import { isSeen } from "./seen";
import { open as openAll, settings } from "./settings";
import { keepSteps } from "./steps";
import { loadFirst } from "./subscriptions";
import { keepLookingForAsked } from "./tailscale";
import { keepBackingUp } from "./webdav";

/** `open` is the page of the window, or `null` while that is closed. */
export function start(open: () => Page | null) {
  const shown = () => (isSeen() ? open() : null);
  void loadFirst();
  void openAll();
  // The first page always says how many there are.
  const listed = () =>
    shown() === "overview" || shown() === "connections" || (shown() === "rules" && rulesView() === "programs");
  keepFresh(shown, listed, () => settings().traySpeed);
  keepHealthy(() => shown() !== null);
  keepRuleSets();
  keepReminding();
  keepBackingUp();
  keepAnswering();
  keepSteps();
  keepLookingAtGateway();
  keepLookingForAsked();
  void loadExits().catch(() => {});
}
