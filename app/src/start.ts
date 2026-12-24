// What the app does while it runs, whether its window shows or not.
import { keepHealthy } from "./health";
import { keepFresh } from "./kernel";
import type { Page } from "./navigation";
import { keepReminding } from "./reminders";
import { keepRuleSets } from "./rule-sets";
import { open } from "./settings";
import { load } from "./subscriptions";

/** `shown` is the page in sight, or `null` while the window is closed. */
export function start(shown: () => Page | null) {
  void load().catch(() => {});
  void open();
  keepFresh(shown);
  keepHealthy();
  keepRuleSets();
  keepReminding();
}
