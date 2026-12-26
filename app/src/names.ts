// What the window calls the ways the kernel has names of its own for.
import { t, type TranslationKey } from "./i18n";

const NAMES: Record<string, TranslationKey> = {
  DIRECT: "target.direct",
  REJECT: "target.reject",
  "NO-NODE": "target.none",
};

/** What a group without any node holds: it refuses connections. */
export const NOWHERE = "NO-NODE";

export const targetName = (target: string) => (NAMES[target] ? t(NAMES[target]) : target);
