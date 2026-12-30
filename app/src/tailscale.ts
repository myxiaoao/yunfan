// The Tailscale network the kernel is in, as the window shows it.
import { openUrl } from "nsh";
import { Tailscale, type TailscaleState } from "app-native";
import { newDraft } from "./drafts";
import { t } from "./i18n";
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

/** What needs the user for the network to work; empty when nothing does. */
export function tailnetNeeds(of: TailscaleState | null = tailnet()): string {
  if (of?.state === "login") return t("tailscale.needsLogin");
  return of?.state === "locked" ? t("tailscale.locked") : "";
}
