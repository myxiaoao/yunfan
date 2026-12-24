// The keys people expect to work everywhere.
import { keymap } from "nsh";

/** Runs `close` on Escape while the caller lives, also while the user types. */
export const onEscape = (close: () => void) => void keymap.bind("escape", close, { when: "always" });

/** Runs `find` on Command F while the caller lives. */
export const onFind = (find: () => void) => void keymap.bind("mod+f", find, { when: "always" });
