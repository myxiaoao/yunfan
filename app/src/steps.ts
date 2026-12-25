// What is left to do for a new user, one step at a time.
import { effect, Storage } from "nsh";
import { Subscriptions, Updates } from "app-native";
import { isRunning, restarting, status } from "./kernel";
import { state } from "./state";
import { takesTraffic } from "./status";
import { isLoaded, subscriptions } from "./subscriptions";
import { isMissing } from "./updates";

/** Where it is stored that the user got through. */
const DONE = "steps.done";

/** Taken for done until the storage says otherwise, so nothing flashes by. */
const [isDone, setDone] = state(true);

export type Step = "install" | "subscribe" | "start" | "take";

export function step(): Step | null {
  if (isMissing()) return "install";
  if (!isLoaded()) return null;
  if (!subscriptions().length) return "subscribe";
  if (status().kind === "stopped" && !restarting()) return "start";
  return !isDone() && isRunning() && !takesTraffic() ? "take" : null;
}

/** Whether the user is still on the way there. */
export const isNew = () => !isDone();

export function finishSteps() {
  setDone(true);
  Storage.setItem(DONE, "yes").catch(() => {});
}

/** Follows the user until they are through. */
export function keepSteps() {
  void Storage.getItem(DONE).then(
    (stored) => setDone(stored != null),
    () => {},
  );
  effect(() => {
    const isThrough = !isDone() && isRunning() && takesTraffic() && subscriptions().length > 0;
    // Not inside the effect, which reads what this writes.
    if (isThrough) queueMicrotask(finishSteps);
  });
}

/** Whether there is something to set up before anything works. */
export async function needsSetup(): Promise<boolean> {
  const [version, all] = await Promise.all([Updates.installed(), Subscriptions.list()]);
  return !version || !all.length;
}
