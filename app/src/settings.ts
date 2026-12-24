// The settings as the window shows them.
import { signal } from "nsh";
import { Application } from "nsh/desktop";
import { Kernel, Settings, type SettingsState } from "app-native";
import { message, restart, toggle } from "./kernel";
import { askToNotify } from "./notify";

export const settings = signal<SettingsState>({ tun: false, autoStart: false, authorized: false });
/** Whether the system opens the app at login. The user may change it in the system's settings. */
export const openAtLogin = signal(false);
/** Why the last change failed. */
export const settingsProblem = signal("");
export const changing = signal(false);

/** What the app does once, as it opens. */
export async function open() {
  try {
    await Kernel.cleanUp();
    await read();
    if (settings().autoStart) await toggle();
    await askToNotify();
  } catch (e) {
    settingsProblem.set(message(e));
  }
}

export function setTun(on: boolean) {
  return change(async () => {
    if (on && !settings().authorized) await Settings.authorize();
    await Settings.setTun(on);
    await restart();
  });
}

export function authorize() {
  return change(async () => {
    await Settings.authorize();
    // The kernel that runs was started without the permission.
    await restart();
  });
}

export const setAutoStart = (on: boolean) => change(() => Settings.setAutoStart(on));

export const setOpenAtLogin = (on: boolean) => change(() => Application.setLaunchAtLogin(on));

export async function read() {
  settings.set(await Settings.get());
  openAtLogin.set(await Application.launchAtLogin());
}

async function change(action: () => Promise<unknown>) {
  if (changing()) return;
  changing.set(true);
  settingsProblem.set("");
  try {
    await action();
  } catch (e) {
    settingsProblem.set(message(e));
  } finally {
    await read().catch(() => {});
    changing.set(false);
  }
}
