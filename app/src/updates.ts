// New versions of the kernel, and of the app itself.
import { appInfo, cleanup, Storage } from "nsh";
import { checkForUpdate, downloadUpdate, installAndRestart } from "nsh/updater";
import { Updates, type AppRelease } from "app-native";
import { bytes, versionText } from "./format";
import { clauses, t } from "./i18n";
import { message, refreshGroups } from "./kernel";
import { notify } from "./notify";
import { forgetKept, relaunch } from "./relaunch";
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
/** What the update of the app is doing, or why it did not go on. */
const [appNote, setAppNote] = state("");
const [updatingApp, setUpdatingApp] = state(false);
const [checkingApp, setCheckingApp] = state(false);
export { appNote, appRelease, available, checkingApp, installed, isMissing, updateNote, updating, updatingApp };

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
    if (!state.newer && !quiet) setUpdateNote(t("updates.latest"));
  } catch (e) {
    if (!quiet) setUpdateNote(t("updates.checkFailed", { reason: message(e) }));
  } finally {
    setUpdating("");
  }
}

export async function install() {
  if (updating()) return;
  const done = isMissing() ? t("updates.installed") : t("updates.updated");
  setUpdating("install");
  setUpdateNote(t("updates.connecting"));
  const timer = setInterval(() => {
    const now = Updates.progress();
    if (now) setUpdateNote(progressText(now.done, now.total));
  }, PROGRESS_MS);
  try {
    await Updates.install();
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
  done === total
    ? t("updates.verifying")
    : t("updates.progress", { done: bytes(done), total: total ? ` / ${bytes(total)}` : "" });

/** Where GitHub cannot be reached there is a way without this app. */
const problemText = (reason: string) =>
  /连不上|not reach/.test(reason) ? t("updates.unreachable", { reason }) : reason;

/** Puts the new version in the place of this one, and goes on with it. */
export async function updateApp() {
  if (updatingApp()) return;
  setUpdatingApp(true);
  setAppNote(t("updates.connecting"));
  try {
    const found = await checkForUpdate();
    if (!found) throw new Error(t("updates.noFile"));
    if (!found.canInstall) throw new Error(t("updates.notHere"));
    await downloadUpdate(({ received, total }) => setAppNote(progressText(received, total ?? 0)));
    setAppNote(t("updates.verifying"));
    // Without a way back it is an update as any other.
    await Updates.guardApp(found.version).catch(() => {});
    await relaunch(installAndRestart);
  } catch (e) {
    await Updates.appOpened().catch(() => {});
    setAppNote(t("updates.appFailed", { reason: message(e) }));
  } finally {
    setUpdatingApp(false);
  }
}

/** What is still to come up after the first look of the app counts as open too. */
const OPENED_MS = 2000;
let isSettled = false;

/** Says that this version works, once it does. One that could not leaves the version before, which tells of it. */
export function settle() {
  const timer = setTimeout(async () => {
    isSettled = true;
    await forgetKept();
    const failed = await Updates.appOpened().catch(() => null);
    if (!failed) return;
    const text = t("updates.wentBack", { version: versionText(failed) });
    setAppNote(text);
    notify(t("updates.wentBackTitle"), text, "app-update");
  }, OPENED_MS);
  cleanup(() => clearTimeout(timer));
}

/** The same for one that quits before that: the user did it, so it works. Later the app may quit for an update, which
 * waits for the next version by then. */
export const settleAtQuit = () => (isSettled ? null : Updates.appOpened().catch(() => null));

/** Looks for a new version of the app. Through the kernel too, which the update itself cannot use.
 *  A `quiet` one says nothing of what goes wrong: nobody asked for it. */
export async function checkApp(quiet = false) {
  const version = appInfo().version;
  if (!version || checkingApp() || updatingApp()) return;
  setCheckingApp(true);
  setAppNote("");
  try {
    const found = (await Updates.app(version)) ?? null;
    setAppRelease(found);
    if (!found && !quiet) setAppNote(t("updates.latest"));
  } catch (e) {
    if (!quiet) setAppNote(t("updates.checkFailed", { reason: message(e) }));
  } finally {
    setCheckingApp(false);
  }
}

/** Looks for a new version once a day, while the caller lives, and tells of each once. */
export function keepChecking() {
  void Updates.installed().then(setVersion, () => {});
  const look = async () => {
    // A new user is asked to install one, and needs no news of it.
    if (!isMissing()) await check(true);
    await checkApp(true);
    await tell("kernel", isMissing() ? "" : available(), t("updates.kernel"), t("updates.kernelHow"));
    await tell("app", appRelease()?.version ?? "", t("updates.app"), t("updates.appHow"));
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
  notify(title, clauses([versionText(version), how]), `${what}-update`);
  await Storage.setItem(TOLD, JSON.stringify({ ...told, [what]: version })).catch(() => {});
}
