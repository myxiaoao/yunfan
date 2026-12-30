// The Tailscale network the kernel is in, as the window shows it, and what its devices want of this Mac.
import { cleanup, openUrl } from "nsh";
import { Tailscale, type AskedPort, type TailscaleState } from "app-native";
import { newDraft } from "./drafts";
import { t } from "./i18n";
import { isRunning } from "./kernel";
import { notify } from "./notify";
import { change, changing, settings } from "./settings";
import { state } from "./state";
import { confirm } from "./ui/dialog";
import { glide } from "./ui/motion";

/** How this Mac stands with it, or `null` before the first look. */
const [tailnet, setTailnet] = state<TailscaleState | null>(null);
export { tailnet };

let looking = false;
/** Asks the kernel, which takes a moment: not again before it has answered. */
export async function lookAtTailnet() {
  if (looking) return;
  looking = true;
  try {
    setTailnet(await Tailscale.state());
  } catch {
    // The kernel may only be about to start or to load its config again.
    setTailnet(null);
  } finally {
    looking = false;
  }
}

const act = (action: () => Promise<unknown>) =>
  change("tailscale", async () => {
    await action();
    setTailnet(null);
    void lookAtTailnet();
  });

export const setTailscale = (on: boolean) => act(() => Tailscale.setOn(on));
export const setTailscaleAwake = (on: boolean) => change("tailscale", () => Tailscale.setAwake(on));
export const setTailscaleRoutes = (on: boolean) => act(() => Tailscale.setRoutes(on));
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
export type TailscaleField = "ports" | "server";
const form = newDraft<{ of: TailscaleField; text: string }>(
  (d) => (d.of === "ports" ? t("tailscale.ports") : t("tailscale.server")),
  glide,
);
export const { now: tailscaleDraft, change: changeTailscaleDraft, leave: leaveTailscaleDraft } = form;
export const editTailscale = (of: TailscaleField) =>
  tailscaleDraft()?.of === of
    ? form.leave()
    : form.open({ of, text: of === "ports" ? settings().tailscalePorts.join(", ") : settings().tailscaleServer });
export async function saveTailscaleDraft() {
  const now = tailscaleDraft();
  if (!now || changing()) return;
  const save = now.of === "ports" ? () => Tailscale.setPorts(now.text) : () => Tailscale.setServer(now.text);
  if (await act(save)) form.close();
}

/** What people know by a port. The screen of a Mac has some for UDP beside its own. */
const SERVICES: Record<number, () => string> = {
  22: () => "SSH",
  80: () => "HTTP",
  443: () => "HTTPS",
  445: () => t("tailscale.files"),
  3283: () => t("tailscale.remoteDesktop"),
  5900: () => t("tailscale.screen"),
  5901: () => t("tailscale.screen"),
  5902: () => t("tailscale.screen"),
  21118: () => "RustDesk",
  21119: () => "RustDesk",
};
const serviceOf = (port: number) => SERVICES[port]?.() ?? "";
/** A port with what it is for, when that is known. */
export const portName = (port: number) =>
  serviceOf(port) ? t("tailscale.portOf", { port, service: serviceOf(port) }) : String(port);

const [unused, setUnused] = state<number[]>([]);
export const lookAtPorts = async () => setUnused(await Tailscale.unusedPorts().catch(() => []));
/** The open ports nobody listens at. A service that is there may open its others only when they are needed. */
export function unusedPorts(): number[] {
  const open = settings().tailscalePorts;
  const used = open.filter((port) => !unused().includes(port)).map(serviceOf);
  return open.filter((port) => unused().includes(port) && !(serviceOf(port) && used.includes(serviceOf(port))));
}

const ASKED_MS = 5000;
/** More at once are some program that tries them all: that is told once, without a button for each. */
const MANY = 3;
/** What stands before the port in the name of a notification: its button can start the app anew. */
const PORT = "tailscale-port:";
const [askedPorts, setAskedPorts] = state<AskedPort[]>([]);
export { askedPorts };
let told: number[] = [];

/** The ports that wait for the user, which may be told of. */
async function lookForAsked() {
  const now = settings().tailscale ? await Tailscale.asked() : [];
  const news = now.filter((a) => !told.includes(a.port));
  // One that is closed later is news again.
  told = now.map((a) => a.port);
  setAskedPorts(now);
  if (news.length > MANY)
    notify(t("tailscale.asksMany", { count: news.length }), t("tailscale.asksManyDetail"), "tailscale");
  else for (const asked of news) tellOf(asked);
}

const tellOf = (asked: AskedPort) =>
  notify(asksFor(asked), t("tailscale.asksDetail"), PORT + asked.port, [
    { id: "allow", label: t("tailscale.allow") },
    { id: "ignore", label: t("tailscale.ignore") },
  ]);
export const asksFor = (a: AskedPort) =>
  t("tailscale.asks", { device: a.device, port: (a.udp ? "UDP " : "") + portName(a.port) });

/** Looks while the caller lives, also without a window. */
export function keepLookingForAsked() {
  const timer = setInterval(() => {
    if (isRunning() || askedPorts().length) void lookForAsked().catch(() => {});
  }, ASKED_MS);
  cleanup(() => clearInterval(timer));
}

const decide = (action: () => Promise<unknown>) =>
  change("tailscale", async () => {
    await action();
    await lookForAsked();
  });
export const allowPort = (port: number) => decide(() => Tailscale.openPort(port));
export const ignorePort = (port: number) => decide(() => Tailscale.ignorePort(port));

/** Does what the button of a notification says, when it is one about a port. Whether the window has anything to show. */
export function answerPort(id: string, action: string | null): boolean {
  if (!id.startsWith(PORT) || !action) return true;
  const port = Number(id.slice(PORT.length));
  void (action === "allow" ? allowPort(port) : ignorePort(port));
  return action === "allow";
}

/** What needs the user for the network to work; empty when nothing does. */
export function tailnetNeeds(of: TailscaleState | null = tailnet()): string {
  if (of?.state === "login") return t("tailscale.needsLogin");
  if (of?.state === "locked") return t("tailscale.locked");
  return askedPorts().map(asksFor).join(t("common.semicolon"));
}
