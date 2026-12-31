// The keys that work whichever app is in front.
import { effect, Storage } from "nsh";
import { focusedWindow, GlobalShortcut } from "nsh/desktop";
import { t } from "./i18n";
import { isRunning, mode, MODES, modeLabel, proxyProblem, setMode, status, toggle } from "./kernel";
import { notify } from "./notify";
import { setSystemProxy, settings, setTun } from "./settings";
import { state } from "./state";

const KEYS = "global-keys";

export const ACTIONS = ["window", "kernel", "system-proxy", "tun", "mode"] as const;
export type Action = (typeof ACTIONS)[number];
export const nameOf = (action: Action) => t(`globalKeys.${action}`);

/** The keys of each, as `ShortcutInput` writes them. There are none until the user chooses some. */
const [globalKeys, setGlobalKeys] = state<Partial<Record<Action, string>>>({});
/** Those that another app has. */
const [taken, setTaken] = state<Action[]>([]);
/** Why the last ones were not taken over. */
const [keysProblem, setKeysProblem] = state("");
/** While new ones are pressed the old ones must not act. */
const [isRecording, setRecording] = state(false);
export { globalKeys, keysProblem, setKeysProblem, setRecording, taken };

/** With fewer, keys that all apps have would stop to work in them, as those that copy. */
export const isEnough = (keys: string) => {
  const parts = keys.split("+").filter((part) => part !== "");
  return /^f\d+$/.test(parts.at(-1) ?? "") || parts.length > 2;
};

export function setKeys(action: Action, keys: string) {
  setKeysProblem("");
  const other = ACTIONS.find((a) => a !== action && keys !== "" && globalKeys()[a] === keys);
  if (other) return setKeysProblem(t("globalKeys.used", { name: nameOf(other) }));
  if (keys !== "" && !isEnough(keys)) return setKeysProblem(t("globalKeys.tooFew"));
  const { [action]: _, ...rest } = globalKeys();
  const next = keys === "" ? rest : { ...rest, [action]: keys };
  setGlobalKeys(next);
  Storage.setItem(KEYS, JSON.stringify(next)).catch(() => {});
}

/** What pressing them does, and what is to be told of it, as no window may show it. A failure tells of itself. */
async function run(action: Action): Promise<string | null> {
  if (action === "kernel") {
    // It is on its way already, and tells of itself when it does not get there.
    if (status().kind === "starting") return null;
    await toggle();
    if (status().kind === "failed") return null;
    return isRunning() ? t("globalKeys.started") : t("globalKeys.stopped");
  }
  if (action === "system-proxy") {
    const on = !settings().systemProxy;
    if (!(await setSystemProxy(on)) || proxyProblem()) return null;
    if (!on) return t("globalKeys.proxyOff");
    return t(isRunning() ? "globalKeys.proxyOn" : "globalKeys.proxyLater");
  }
  if (action === "tun") {
    const on = !settings().tun;
    const before = isRunning();
    if (!(await setTun(on)) || (before && !isRunning())) return null;
    if (!on) return t("globalKeys.tunOff");
    return t(before ? "globalKeys.tunOn" : "globalKeys.tunLater");
  }
  if (!isRunning()) return t("globalKeys.notRunning");
  const next = MODES[(MODES.findIndex((m) => m.mode === mode()) + 1) % MODES.length]!;
  await setMode(next.mode);
  return mode() === next.mode ? t("globalKeys.modeNow", { mode: modeLabel() }) : null;
}

async function press(action: Action, show: () => void) {
  if (action === "window") return show();
  const told = await run(action);
  if (told && !focusedWindow()) notify(t("app.name"), told, "keys");
}

/** Listens for them as long as the app runs. `show` opens the window. */
export function keepListening(show: () => void) {
  void Storage.getItem(KEYS).then(
    (stored) => stored && setGlobalKeys(JSON.parse(stored) as Partial<Record<Action, string>>),
    () => {},
  );
  effect(() => {
    const chosen = Object.entries(globalKeys()) as [Action, string][];
    GlobalShortcut.unregisterAll();
    if (isRecording()) return;
    const listen = async ([action, keys]: [Action, string]) => {
      const isOurs = await GlobalShortcut.register(keys, () => void press(action, show)).catch(() => false);
      return isOurs ? [] : [action];
    };
    void Promise.all(chosen.map(listen)).then((refused) => setTaken(refused.flat()));
  });
}
