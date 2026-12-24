// System notifications, for what happens while the window is closed.
import { Notifications } from "nsh";

/** Asks once whether the app may notify. */
export async function askToNotify() {
  const permission = await Notifications.permission().catch(() => "unavailable");
  if (permission === "default") await Notifications.requestPermission().catch(() => {});
}

export function notify(title: string, body: string) {
  // Without the permission the window still tells.
  Notifications.show({ id: "kernel", title, body }).catch(() => {});
}
