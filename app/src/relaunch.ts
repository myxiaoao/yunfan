// Restarting the app, which then goes on as it was.
import { Storage } from "nsh";
import { Application, Window } from "nsh/desktop";
import { restarting, status } from "./kernel";

/** What was going on as the app was restarted. */
interface Kept {
  kernel: boolean;
  window: boolean;
}

/** Where that is stored until the next start. */
const KEPT = "restart.kept";

export const restartApp = () => relaunch(() => Application.restart());

/** The kernel ends with the app, and starts with it again when it was on. `restart` only comes back to say why
 * it did not. */
export async function relaunch(restart: () => void | Promise<void>) {
  // Also one that is only on its way there, or that the user wanted and did not get.
  const kept: Kept = { kernel: status().kind !== "stopped" || restarting(), window: Window.get("main") != null };
  await Storage.setItem(KEPT, JSON.stringify(kept)).catch(() => {});
  try {
    await restart();
  } catch (e) {
    await Storage.removeItem(KEPT).catch(() => {});
    throw e;
  }
}

let found: Promise<Kept | null> | undefined;

/** What to go on with; `null` when the app was not restarted by its own hand. */
export const kept = () => (found ??= take());

async function take(): Promise<Kept | null> {
  const stored = await Storage.getItem(KEPT).catch(() => null);
  return stored ? (JSON.parse(stored) as Kept) : null;
}

/** To be called once the app is open. It is only for this start, as the user may close the app in another state;
 * but when this version cannot open, the one before goes on with it. */
export const forgetKept = () => kept().then(() => Storage.removeItem(KEPT).catch(() => {}));
