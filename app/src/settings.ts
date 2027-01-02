// The settings as the window shows them.
import { setColorScheme, setTheme, untracked } from "nsh";
import { Application, focusedWindow } from "nsh/desktop";
import { setLocale } from "nsh/i18n";
import { Gateway, Kernel, Settings, type DelayTest, type KernelOptions, type SettingsState } from "app-native";
import { t } from "./i18n";
import { ALL, isRunning, message, refreshGroups, restart, syncDns, syncProxy, test, toggle } from "./kernel";
import theme from "../theme.json";
import { notify } from "./notify";
import { kept } from "./relaunch";
import { state } from "./state";

const [settings, setSettings] = state<SettingsState>({
  tun: false,
  blockIpv6: true,
  publicDns: false,
  autoStart: false,
  traySpeed: false,
  systemProxy: false,
  bypass: [],
  font: "",
  appearance: "system",
  language: "system",
  port: null,
  ruleSetMinutes: null,
  autoSwitch: false,
  delayConnects: false,
  agent: "off",
  agentUsage: false,
  share: "off",
  shareUser: "",
  addresses: [],
  forwarding: false,
  keepAwake: true,
  authorized: false,
  tailscale: false,
  tailscaleServer: "",
  tailscaleRoutes: false,
  tailscalePorts: [],
  tailscaleOnly: [],
  tailscaleNetworks: [],
  tailscaleExit: false,
  tailscaleDirectPort: null,
  tailscaleRelay: "",
  tailscaleAwake: true,
});
/** What the window looks like: as the system does, or always the same. */
export type Appearance = Parameters<typeof setColorScheme>[0];
export const APPEARANCES: { value: Appearance; label: string; testID: string }[] = [
  {
    value: "system",
    get label() {
      return t("settings.system");
    },
    testID: "appearance-system",
  },
  {
    value: "light",
    get label() {
      return t("settings.light");
    },
    testID: "appearance-light",
  },
  {
    value: "dark",
    get label() {
      return t("settings.dark");
    },
    testID: "appearance-dark",
  },
];
/** The language of the window: the system's, or always the same. */
export type Language = "system" | "zh" | "en";
/** Each by its own name, so that people find theirs in a window they cannot read. */
export const LANGUAGES: { value: Language; label: string; testID: string }[] = [
  {
    value: "system",
    get label() {
      return t("settings.system");
    },
    testID: "language-system",
  },
  {
    value: "zh",
    get label() {
      return t("settings.chinese");
    },
    testID: "language-zh",
  },
  {
    value: "en",
    get label() {
      return t("settings.english");
    },
    testID: "language-en",
  },
];
/** Whether the system opens the app at login. The user may change it in the system's settings. */
const [openAtLogin, setShownOpenAtLogin] = state(false);
/** What a problem is shown at: a setting, or the page for what went wrong as the app opened. */
export type Subject =
  | "page"
  | "tun"
  | "block-ipv6"
  | "public-dns"
  | "system-proxy"
  | "bypass"
  | "port"
  | "ports"
  | "share"
  | "networks"
  | "tailscale"
  | "delay-way"
  | "delay-test"
  | "rule-sets"
  | "auto-switch"
  | "kernel"
  | "names"
  | "open-at-login"
  | "auto-start"
  | "tray-speed"
  | "font"
  | "appearance"
  | "language"
  | "authorize"
  | "agent";
/** What other programs may ask of the app. */
export type AgentAccess = "off" | "read" | "control";
/** Why the last change failed, and of what; `seen` once the place beside the setting that said so is gone. */
const [settingsProblem, setSettingsProblem] = state<{ of: Subject; text: string; seen?: boolean } | null>(null);
const [changing, setChanging] = state(false);
export { changing, openAtLogin, settings, settingsProblem };

/** What the app does once, as it opens. */
export async function open() {
  try {
    await Kernel.cleanUp();
    // A proxy left by an app that was killed points to no kernel until one starts. Before the settings are read,
    // which may be damaged.
    await syncProxy();
    await read();
    if (settings().autoStart || (await kept())?.kernel) await toggle();
  } catch (e) {
    const text = message(e);
    setSettingsProblem({ of: "page", text });
    // Opened at login there is no window, and all traffic goes around the kernel.
    if (!isRunning() && !focusedWindow()) notify(t("kernel.notStarted"), t("kernel.goesDirect") + text, "settings");
  }
}

export function setTun(on: boolean) {
  return change("tun", async () => {
    if (on && !settings().authorized) await Settings.authorize();
    await Settings.setTun(on);
    await restart();
  });
}

export const setBlockIpv6 = (on: boolean) => change("block-ipv6", () => Settings.setBlockIpv6(on));

export function setPublicDns(on: boolean) {
  return change("public-dns", async () => {
    await Settings.setPublicDns(on);
    await syncDns();
  });
}

export function authorize() {
  return change("authorize", async () => {
    await Settings.authorize();
    // The kernel that runs was started without the permission.
    await restart();
  });
}

/** Takes the kernel's permission back, and with it what needs that. */
export function revoke() {
  return change("authorize", async () => {
    await Settings.revoke();
    await Settings.setTun(false);
    // The one that runs still is root.
    await restart();
  });
}

export function setSystemProxy(on: boolean) {
  return change("system-proxy", async () => {
    await Settings.setSystemProxy(on);
    await syncProxy();
  });
}

export function setBypass(hosts: string[]) {
  return change("bypass", async () => {
    await Settings.setBypass(hosts);
    await syncProxy();
  });
}

export function setPort(port: number) {
  return change("port", async () => {
    await Settings.setPort(port);
    await syncProxy();
    await refreshGroups();
  });
}

export function setDelayTest(test: DelayTest) {
  return change("delay-test", async () => {
    await Settings.setDelayTest(test);
    await refreshGroups();
  });
}

export function setOptions(options: KernelOptions) {
  return change("kernel", async () => {
    await Settings.setOptions(options);
    await refreshGroups();
  });
}

export const setNames = (text: string) => change("names", () => Settings.setNames(text));
export const setRuleSetMinutes = (minutes: number | null) =>
  change("rule-sets", () => Settings.setRuleSetMinutes(minutes));
export const setAutoSwitch = (on: boolean) => change("auto-switch", () => Settings.setAutoSwitch(on));
export const setAgent = (access: AgentAccess) => change("agent", () => Settings.setAgent(access));
export const setAgentUsage = (on: boolean) => change("agent", () => Settings.setAgentUsage(on));
/** What other devices of the network may use. */
export type Share = "off" | "proxy" | "gateway";
export const setShare = (share: Share) => change("share", () => Settings.setShare(share));
/** Has the proxy port ask other devices for these; an empty name lets all in. */
export const setShareLogin = (user: string, password: string) =>
  change("share", () => Settings.setShareLogin(user, password));
/** Whether this Mac stays awake while it is a gateway and has power. */
export const setKeepAwake = (on: boolean) => change("share", () => Gateway.setKeepAwake(on));
export const setAutoStart = (on: boolean) => change("auto-start", () => Settings.setAutoStart(on));
/** The numbers of the other way are gone by then, so all nodes are tested anew. */
export async function setDelayConnects(on: boolean) {
  const isSet = await change("delay-way", () => Settings.setDelayConnects(on));
  if (isSet && isRunning()) await test(ALL);
}
export const setTraySpeed = (on: boolean) => change("tray-speed", () => Settings.setTraySpeed(on));
export const setOpenAtLogin = (on: boolean) => change("open-at-login", () => Application.setLaunchAtLogin(on));
export const setFont = (family: string) => change("font", () => Settings.setFont(family));
export const setAppearance = (appearance: Appearance) => change("appearance", () => Settings.setAppearance(appearance));
export const setLanguage = (language: Language) => change("language", () => Settings.setLanguage(language));

export async function read() {
  const next = await Settings.get();
  if (next.font !== settings().font) useFont(next.font);
  if (next.appearance !== settings().appearance) setColorScheme(next.appearance as Appearance);
  if (next.language !== settings().language) setLocale(next.language === "system" ? null : next.language);
  setSettings(next);
  setShownOpenAtLogin(await Application.launchAtLogin());
}

function useFont(family: string) {
  // The whole theme is replaced, so the app's own colors go along.
  setTheme(family ? { cssVars: { ...theme.cssVars, theme: { "font-sans": `"${family}", sans-serif` } } } : null);
}

export const reportProblem = (of: Subject, text: string) => setSettingsProblem({ of, text });
export const dismissProblem = () => setSettingsProblem(null);

/** The settings in sight that say beside them what is wrong with them: each place as often as it is there. */
const [beside, setBeside] = state<Subject[]>([]);

/** Notes that a place beside this setting came into sight. What it gives is for when that goes: what the user saw there
 * need not follow them. */
export function sayBeside(of: Subject): () => void {
  untracked(() => setBeside([...beside(), of]));
  return () =>
    untracked(() => {
      const problem = settingsProblem();
      if (problem?.of === of) setSettingsProblem({ ...problem, seen: true });
      const at = beside().indexOf(of);
      setBeside(beside().filter((_, i) => i !== at));
    });
}

export const isSaidBeside = (of: Subject) => beside().includes(of);

/** Why the last change of a setting failed, when nothing in sight says it beside the setting. */
export function problemElsewhere(): string {
  const problem = settingsProblem();
  return problem && !problem.seen && !isSaidBeside(problem.of) ? problem.text : "";
}

/** What the user answers the system's question for the password with. */
const CANCELLED = /^(已取消|Cancelled)/;

/** Whether the change was made. */
export async function change(of: Subject, action: () => Promise<unknown>): Promise<boolean> {
  if (changing()) return false;
  setChanging(true);
  setSettingsProblem(null);
  try {
    await action();
    return true;
  } catch (e) {
    const text = message(e);
    setSettingsProblem({ of, text });
    // From the tray there is no page to say it.
    if (!focusedWindow() && !CANCELLED.test(text)) notify(t("settings.failed"), text, "settings");
    return false;
  } finally {
    await read().catch(() => {});
    setChanging(false);
  }
}
