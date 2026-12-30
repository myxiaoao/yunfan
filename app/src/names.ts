// What the window calls the ways the kernel has names of its own for.
import { t, type TranslationKey } from "./i18n";

/** Where the kernel sends what is for the Tailscale network. */
export const TAILSCALE = "TAILSCALE";

const NAMES: Record<string, TranslationKey> = {
  DIRECT: "target.direct",
  REJECT: "target.reject",
  "NO-NODE": "target.none",
  [TAILSCALE]: "target.tailscale",
};

/** What a group without any node holds: it refuses connections. */
export const NOWHERE = "NO-NODE";
/** Whether this leads out without a node: straight on, or to the devices of the user's own. */
export const isWithoutNode = (target: string) => target === "DIRECT" || target === TAILSCALE;

export const targetName = (target: string) => (NAMES[target] ? t(NAMES[target]) : target);
