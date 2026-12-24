// New versions of the kernel.
import { cleanup, signal } from "nsh";
import { Updates } from "app-native";
import { message, refreshGroups } from "./kernel";
import { notify } from "./notify";

const CHECK_MS = 24 * 60 * 60_000;
/** The network may not be up as the app opens at login. */
const FIRST_CHECK_MS = 60_000;

export const installed = signal("");
/** The version to update to, or empty. */
export const available = signal("");
export const updating = signal<"" | "check" | "install">("");
export const updateNote = signal("");

export async function check() {
  if (updating()) return;
  updating.set("check");
  updateNote.set("");
  try {
    const state = await Updates.check();
    installed.set(state.installed);
    available.set(state.newer ? state.latest : "");
    if (!state.newer) updateNote.set("已是最新版本");
  } catch (e) {
    updateNote.set(message(e));
  } finally {
    updating.set("");
  }
}

export async function install() {
  if (updating()) return;
  updating.set("install");
  updateNote.set("");
  try {
    await Updates.install();
    available.set("");
    updateNote.set("更新完成");
  } catch (e) {
    updateNote.set(message(e));
  } finally {
    installed.set(await Updates.installed().catch(() => installed()));
    updating.set("");
    await refreshGroups();
  }
}

/** Looks for a new version once a day, while the caller lives, and tells of each once. */
export function keepChecking() {
  void Updates.installed().then(installed.set, () => {});
  let told = "";
  const look = async () => {
    await check();
    if (available() && available() !== told) {
      told = available();
      notify("sing-box 有新版本", `${available()} 可以在设置中安装`);
    }
  };
  const first = setTimeout(look, FIRST_CHECK_MS);
  const timer = setInterval(look, CHECK_MS);
  cleanup(() => {
    clearTimeout(first);
    clearInterval(timer);
  });
}
