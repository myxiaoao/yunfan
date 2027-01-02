// The Tailscale network the kernel is in, as the window shows it, and what its devices want of this Mac.
import { cleanup, openUrl } from "nsh";
import { Tailscale, type AskedPort, type PortDevice, type TailnetDevice, type TailscaleState } from "app-native";
import { newDraft } from "./drafts";
import { date } from "./format";
import { listed, t } from "./i18n";
import { isRunning } from "./kernel";
import { notify } from "./notify";
import { familyOf, OFFERED, portName } from "./port-names";
import { change, changing, read, settings } from "./settings";
import { state } from "./state";
import { confirm } from "./ui/dialog";
import { glide } from "./ui/motion";

/** How this Mac stands with it, or `null` before the first look. */
const [tailnet, setTailnet] = state<TailscaleState | null>(null);
export { tailnet };

/** The network that the settings were for when they were read. */
let entered: string | null = null;
let looking = false;
/** Whether something changed while the kernel was asked, so its answer is of before. */
let isOld = false;
/** Asks the kernel, which takes a moment: not again before it has answered. */
export async function lookAtTailnet() {
  if (looking) return;
  looking = true;
  try {
    let now: TailscaleState;
    do {
      isOld = false;
      now = await Tailscale.state();
    } while (isOld);
    setTailnet(now);
    // What is open to its devices came back with the network, or went, and nobody pressed anything here.
    if (entered !== now.entered) await read();
    entered = now.entered;
  } catch {
    // The kernel may only be about to start or to load its config again.
    setTailnet(null);
  } finally {
    looking = false;
  }
}

/** This Mac as the network has it, or `null` when that is not known. */
const [ownDevice, setOwnDevice] = state<TailnetDevice | null>(null);
export { ownDevice };
export const lookAtOwnDevice = async () =>
  setOwnDevice(tailnet()?.state === "on" ? await Tailscale.own().catch(() => null) : null);

const WEEK_MS = 7 * 24 * 60 * 60_000;
/** The day the login of this Mac ends, when that is soon; otherwise empty. */
export function loginEnds(): string {
  const end = Date.parse(ownDevice()?.expires ?? "");
  return end - Date.now() < WEEK_MS ? date(end) : "";
}

const act = (action: () => Promise<unknown>) =>
  change("tailscale", async () => {
    await action();
    setTailnet(null);
    setOwnDevice(null);
    isOld = true;
    void lookAtTailnet();
  });

export const setTailscale = (on: boolean) => act(() => Tailscale.setOn(on));
export const setTailscaleAwake = (on: boolean) => change("tailscale", () => Tailscale.setAwake(on));
export const setTailscaleRoutes = (on: boolean) => act(() => Tailscale.setRoutes(on));
export const setTailscaleExit = (on: boolean) => act(() => Tailscale.setExit(on));
/** By which group or node this Mac connects to the relays; empty for the direct way. */
export const setTailscaleRelay = (target: string) => act(() => Tailscale.setRelay(target));
/** Where the user approves what this Mac offers, and removes devices. */
export const openConsole = () => void openUrl("https://login.tailscale.com/admin/machines");
export const logIn = () => void openUrl(tailnet()!.login);

/** It takes another login to come back, and the network may ask for its administrator again. */
export async function logOut() {
  const goOn = await confirm({
    title: t("tailscale.askLogOut"),
    description: t("tailscale.askLogOutDetail"),
    action: t("tailscale.logOutNow"),
  });
  if (goOn) await act(() => Tailscale.logOut());
}

/** What is put in as text, and is the only one open: a problem is told below it. */
export type TailscaleField = "ports" | "networks" | "server" | "direct";
const FIELDS: Record<
  TailscaleField,
  { title: () => string; now: () => string | Promise<string>; save: (text: string) => Promise<void> }
> = {
  ports: {
    title: () => t("tailscale.ports"),
    now: () => settings().tailscalePorts.join(", "),
    save: (text) => Tailscale.setPorts(text),
  },
  networks: {
    title: () => t("tailscale.networks"),
    // Most want the one they are in.
    now: async () => {
      const shared = settings().tailscaleNetworks;
      return (shared.length ? shared : await Tailscale.networks()).join(", ");
    },
    save: (text) => Tailscale.setNetworks(text),
  },
  server: {
    title: () => t("tailscale.server"),
    now: () => settings().tailscaleServer,
    save: (text) => Tailscale.setServer(text),
  },
  direct: {
    title: () => t("tailscale.direct"),
    now: () => String(settings().tailscaleDirectPort ?? ""),
    save: (text) => Tailscale.setDirectPort(text),
  },
};
const form = newDraft<{ of: TailscaleField; text: string }>((d) => FIELDS[d.of].title(), glide);
export const { now: tailscaleDraft, change: changeTailscaleDraft, leave: leaveTailscaleDraft } = form;
export const editTailscale = async (of: TailscaleField) =>
  tailscaleDraft()?.of === of ? form.leave() : form.open({ of, text: await FIELDS[of].now() });
export async function saveTailscaleDraft() {
  if (!changing()) await form.save((now) => act(() => FIELDS[now.of].save(now.text)));
}

/** The ports of these and the open ones that a program listens at; `null` before the first look. */
const [used, setUsed] = state<number[] | null>(null);
const isUsed = (port: number) => used()?.includes(port) ?? true;
export const lookAtPorts = async () =>
  setUsed(await Tailscale.usedPorts([...OFFERED, ...settings().tailscalePorts]).catch(() => null));

/** Those that run here and are not open; the first ones only, as the menu has the rest by their kind. */
export const runningPorts = () => OFFERED.filter((port) => isClosed(port) && used()?.includes(port)).slice(0, 8);
export const isClosed = (port: number) => !settings().tailscalePorts.includes(port);

/** Puts a port into the field for them. Saving is left to the user: it is open to all devices then. */
export async function offerPort(port: number) {
  if (tailscaleDraft()?.of !== "ports") await editTailscale("ports");
  const now = tailscaleDraft();
  if (now?.of !== "ports") return;
  const has = now.text.split(/\D+/).includes(String(port));
  if (!has) changeTailscaleDraft({ text: [now.text.trim().replace(/[,，]$/, ""), port].filter(Boolean).join(", ") });
}
/** The open ports nobody listens at. A service that is there may open its others only when they are needed. */
export function unusedPorts(): number[] {
  const open = settings().tailscalePorts;
  const there = open.filter(isUsed).map(familyOf).filter(Boolean);
  return open.filter((port) => !isUsed(port) && !there.includes(familyOf(port)));
}

/** The only devices that may connect to a port, or `null` when all may. */
export const devicesOf = (port: number): PortDevice[] | null =>
  settings().tailscaleOnly.find((p) => p.port === port)?.devices ?? null;
/** Opens a port to the devices with these addresses only, or to all with `null`. */
export const setPortDevices = (port: number, addresses: string[] | null) =>
  change("tailscale", () => Tailscale.setPortDevices(port, addresses));

const ASKED_MS = 5000;
/** More at once are some program that tries them all: that is told once, without a button for each. */
const MANY = 3;
/** What stands before the port and the device in the name of a notification: its button can start the app anew. */
const PORT = "tailscale-port:";
const [askedPorts, setAskedPorts] = state<AskedPort[]>([]);
export { askedPorts };
let told: string[] = [];
export const askedKey = (a: AskedPort) => `${a.port}:${a.from}`;

/** The ports that wait for the user, which may be told of. */
async function lookForAsked() {
  const now = settings().tailscale ? await Tailscale.asked() : [];
  const news = now.filter((a) => !told.includes(askedKey(a)));
  // One that is closed later is news again.
  told = now.map(askedKey);
  setAskedPorts(now);
  if (news.length > MANY)
    notify(t("tailscale.asksMany", { count: news.length }), t("tailscale.asksManyDetail"), "tailscale");
  else for (const asked of news) tellOf(asked);
}

const tellOf = (asked: AskedPort) =>
  notify(asksFor(asked), t("tailscale.asksDetail"), PORT + askedKey(asked), [
    { id: "allow", label: t("tailscale.allow") },
    { id: "ignore", label: t("tailscale.ignore") },
  ]);
export const asksFor = (a: AskedPort) =>
  t("tailscale.asks", { device: a.device, port: (a.udp ? "UDP " : "") + portName(a.port) });

/** Tells of devices that came to the network, and of what they can use here. */
async function lookForNew() {
  if (!settings().tailscale) return;
  const names = await Tailscale.arrived();
  if (!names.length) return;
  // The network may just have brought back what is open to it.
  await read();
  const open = settings().tailscalePorts.filter((port) => !devicesOf(port));
  const isThrough = settings().tailscaleNetworks.length > 0 || settings().tailscaleExit;
  const detail = () => {
    if (open.length) return t("tailscale.newPorts", { ports: listed(open.map(portName)) });
    return isThrough ? t("tailscale.newThrough") : t("tailscale.newNothing");
  };
  notify(t("tailscale.new", { devices: listed(names) }), detail(), "tailnet-new");
}

export const FILES = "tailnet-files";
/** Tells of files that devices sent. Those that came are in the Downloads folder. */
async function lookForFiles() {
  const all = await Tailscale.received();
  const [came, failed] = [all.filter((f) => !f.problem), all.filter((f) => f.problem)];
  if (came.length) {
    const from = [...new Set(came.map((f) => f.from).filter(Boolean))];
    const title = came.length > 1 ? t("tailscale.gotMany", { count: came.length }) : t("tailscale.got", came[0]!);
    notify(title, from.length ? t("tailscale.gotFrom", { devices: listed(from) }) : t("tailscale.gotDetail"), FILES);
  }
  const first = failed[0];
  if (first) notify(t("tailscale.notSaved", { name: first.name }), first.problem, "tailscale-files");
}
export const showFiles = () => change("tailscale", () => Tailscale.showFiles());

/** Looks while the caller lives, also without a window. */
export function keepLookingForAsked() {
  const timer = setInterval(() => {
    if (isRunning() || askedPorts().length) void lookForAsked().catch(() => {});
    if (isRunning()) void lookForNew().catch(() => {});
    void lookForFiles().catch(() => {});
  }, ASKED_MS);
  cleanup(() => clearInterval(timer));
}

const decide = (action: () => Promise<unknown>) =>
  change("tailscale", async () => {
    await action();
    await lookForAsked();
  });
export const allowPort = (port: number, from: string) => decide(() => Tailscale.allowPort(port, from));
export const ignorePort = (port: number) => decide(() => Tailscale.ignorePort(port));

const PATIENCE_MS = 30_000;
/** Another change can take some seconds, and a button of a notification cannot wait for that by itself. */
async function untilIdle() {
  for (const end = Date.now() + PATIENCE_MS; changing() && Date.now() < end;)
    await new Promise((done) => setTimeout(done, 200));
}

/** Does what the button of a notification says, when it is one about a port. Whether the window has anything to show:
 * also that it did not work. */
export async function answerPort(id: string, action: string | null): Promise<boolean> {
  if (!id.startsWith(PORT) || !action) return true;
  // The address can have colons of its own.
  const [port = "", ...from] = id.slice(PORT.length).split(":");
  await untilIdle();
  const isDone = await (action === "allow" ? allowPort(Number(port), from.join(":")) : ignorePort(Number(port)));
  return action === "allow" || !isDone;
}

/** What its login needs of the user; empty when nothing does. */
export function loginNeeds(): string {
  const state = tailnet()?.state;
  if (state === "login") return t("tailscale.needsLogin");
  if (state === "locked") return t("tailscale.locked");
  return loginEnds() && t("tailscale.ends");
}

/** What needs the user, for the network to work or its devices; empty when nothing does. */
export const tailnetNeeds = () =>
  [loginNeeds(), ...askedPorts().map(asksFor)].filter((need) => need !== "").join(t("common.semicolon"));
