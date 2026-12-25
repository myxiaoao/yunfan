// New versions of the kernel, and of the app itself.
import { appInfo, cleanup, Storage } from "nsh";
import { Updates, type AppRelease } from "app-native";
import { bytes } from "./format";
import { hold, message, refreshGroups } from "./kernel";
import { notify } from "./notify";
import { state } from "./state";

const CHECK_MS = 24 * 60 * 60_000;
/** The network may not be up as the app opens at login. */
const FIRST_CHECK_MS = 60_000;
const PROGRESS_MS = 300;
/** Where the versions that were told of are stored, so a restart does not tell of them again. */
const TOLD = "updates.told";

const [installed, setInstalled] = state("");
/** The version to update to, or empty. */
const [available, setAvailable] = state("");
const [updating, setUpdating] = state<"" | "check" | "install">("");
const [updateNote, setUpdateNote] = state("");
/** Whether there is no kernel yet, as after the app was installed. */
const [isMissing, setMissing] = state(false);
/** A newer version of the app. */
const [appRelease, setAppRelease] = state<AppRelease | null>(null);
export { appRelease, available, installed, isMissing, updateNote, updating };

function setVersion(version: string) {
  setInstalled(version);
  setMissing(version === "");
}

/** A `quiet` one says nothing of what goes wrong: nobody asked for it. */
export async function check(quiet = false) {
  if (updating()) return;
  setUpdating("check");
  setUpdateNote("");
  try {
    const state = await Updates.check();
    setVersion(state.installed);
    setAvailable(state.newer ? state.latest : "");
    if (!state.newer && !quiet) setUpdateNote("已是最新版本");
  } catch (e) {
    if (!quiet) setUpdateNote(`检查更新失败：${message(e)}`);
  } finally {
    setUpdating("");
  }
}

export async function install() {
  if (updating()) return;
  const done = isMissing() ? "安装完成" : "更新完成";
  setUpdating("install");
  setUpdateNote("正在连接 GitHub");
  const timer = setInterval(() => {
    const now = Updates.progress();
    if (now) setUpdateNote(progressText(now.done, now.total));
  }, PROGRESS_MS);
  try {
    // The kernel in use is stopped for the new one.
    await hold(() => Updates.install());
    setAvailable("");
    setUpdateNote(done);
  } catch (e) {
    setUpdateNote(problemText(message(e)));
  } finally {
    clearInterval(timer);
    await Updates.installed().then(setVersion, () => {});
    setUpdating("");
    await refreshGroups();
  }
}

const progressText = (done: number, total: number) =>
  done === total ? "正在检查文件" : `已下载 ${bytes(done)}${total ? ` / ${bytes(total)}` : ""}`;

/** Where GitHub cannot be reached there is a way without this app. */
const problemText = (reason: string) =>
  reason.includes("GitHub") ? `没有下载成功。可以先用其他代理软件打开系统代理，再试一次。（${reason}）` : reason;

/** Looks for a new version of the app. It cannot replace itself, so this only tells. */
export async function checkApp() {
  const version = appInfo().version;
  // Before the first release, or without a network, there is nothing to tell.
  if (version) setAppRelease((await Updates.app(version).catch(() => null)) ?? null);
}

/** Looks for a new version once a day, while the caller lives, and tells of each once. */
export function keepChecking() {
  void Updates.installed().then(setVersion, () => {});
  const look = async () => {
    // A new user is asked to install one, and needs no news of it.
    if (!isMissing()) await check(true);
    await checkApp();
    await tell("kernel", isMissing() ? "" : available(), "sing-box 有新版本", "点击后可以安装");
    await tell("app", appRelease()?.version ?? "", "云帆有新版本", "点击后查看怎样更新");
  };
  const first = setTimeout(look, FIRST_CHECK_MS);
  const timer = setInterval(look, CHECK_MS);
  cleanup(() => {
    clearTimeout(first);
    clearInterval(timer);
  });
}

/** Tells of a version once, also over a restart. */
async function tell(what: "kernel" | "app", version: string, title: string, how: string) {
  if (!version) return;
  const stored = await Storage.getItem(TOLD).catch(() => null);
  const told = stored ? (JSON.parse(stored) as Record<string, string>) : {};
  if (told[what] === version) return;
  notify(title, `${version}，${how}`, `${what}-update`);
  await Storage.setItem(TOLD, JSON.stringify({ ...told, [what]: version })).catch(() => {});
}
