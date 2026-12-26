// What the app does while it runs, whether its window shows or not.
import { keepAnswering } from "./agent";
import { loadExits } from "./exits";
import { keepLookingAtGateway } from "./gateway";
import { keepHealthy } from "./health";
import { keepFresh } from "./kernel";
import { rulesView, type Page } from "./navigation";
import { keepReminding } from "./reminders";
import { keepRuleSets } from "./rule-sets";
import { open, settings } from "./settings";
import { keepSteps } from "./steps";
import { load } from "./subscriptions";

/** `shown` is the page in sight, or `null` while the window is closed. */
export function start(shown: () => Page | null) {
  void load().catch(() => {});
  void open();
  const listed = () => shown() === "connections" || (shown() === "rules" && rulesView() === "programs");
  keepFresh(shown, listed, () => settings().traySpeed);
  keepHealthy(() => shown() !== null);
  keepRuleSets();
  keepReminding();
  keepAnswering();
  keepSteps();
  keepLookingAtGateway();
  void loadExits().catch(() => {});
}
