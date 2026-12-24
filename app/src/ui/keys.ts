// The keys people expect to work everywhere.
import { cleanup, keymap } from "nsh";
import { state } from "../state";

/** Runs `close` on Escape while the caller lives, also while the user types. */
export const onEscape = (close: () => void) => void keymap.bind("escape", close, { when: "always" });

/** What finds something in the page in sight, for the menu bar. */
const [finder, setFinder] = state<{ find: () => void } | null>(null);
export { finder };

/** Runs `find` on Command F, and from the menu bar, while the caller lives. */
export function onFind(find: () => void) {
  const own = { find };
  keymap.bind("mod+f", find, { when: "always" });
  setFinder(own);
  // The next page may have put its own there already.
  cleanup(() => finder() === own && setFinder(null));
}
