// System notifications, for what happens while the window is closed.
import { Notifications, type NotificationAction } from "nsh";

/** Asks once whether the app may notify. */
export async function askToNotify() {
  const permission = await Notifications.permission().catch(() => "unavailable");
  if (permission === "default") await Notifications.requestPermission().catch(() => {});
}

/** A later one with the same `id` takes its place. */
export function notify(title: string, body: string, id = "kernel", actions?: NotificationAction[]) {
  // Without the permission the window still tells.
  Notifications.show({ id, title, body, actions }).catch(() => {});
}
