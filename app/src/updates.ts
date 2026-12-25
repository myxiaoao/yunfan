// New versions of the kernel.
import { cleanup } from "nsh";
import { Updates } from "app-native";
import { message, refreshGroups } from "./kernel";
import { notify } from "./notify";
import { state } from "./state";

const CHECK_MS = 24 * 60 * 60_000;
/** The network may not be up as the app opens at login. */
const FIRST_CHECK_MS = 60_000;

const [installed, setInstalled] = state("");
/** The version to update to, or empty. */
const [available, setAvailable] = state("");
const [updating, setUpdating] = state<"" | "check" | "install">("");
const [updateNote, setUpdateNote] = state("");
/** Whether there is no kernel yet, as after the app was installed. */
const [isMissing, setMissing] = state(false);
export { available, installed, isMissing, updateNote, updating };

function setVersion(version: string) {
  setInstalled(version);
  setMissing(version === "");
}

export async function check() {
  if (updating()) return;
  setUpdating("check");
  setUpdateNote("");
  try {
    const state = await Updates.check();
    setVersion(state.installed);
    setAvailable(state.newer ? state.latest : "");
    if (!state.newer) setUpdateNote("已是最新版本");
  } catch (e) {
    setUpdateNote(message(e));
  } finally {
    setUpdating("");
  }
}

export async function install() {
  if (updating()) return;
  const done = isMissing() ? "安装完成" : "更新完成";
  setUpdating("install");
  setUpdateNote("");
  try {
    await Updates.install();
    setAvailable("");
    setUpdateNote(done);
  } catch (e) {
    setUpdateNote(message(e));
  } finally {
    await Updates.installed().then(setVersion, () => {});
    setUpdating("");
    await refreshGroups();
  }
}

/** Looks for a new version once a day, while the caller lives, and tells of each once. */
export function keepChecking() {
  void Updates.installed().then(setVersion, () => {});
  let told = "";
  const look = async () => {
    await check();
    if (!isMissing() && available() && available() !== told) {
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
