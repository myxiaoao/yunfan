// What pages look up again and again, as long as somebody can see it.
import { cleanup, effect, lifecycle, untracked } from "nsh";

/** Not while the window is closed, minimized or behind others. */
export const isSeen = () => lifecycle() !== "background";

/** Calls `look` each `every` milliseconds while the caller lives and can be seen, and at once when it comes back in
 * sight after it missed a look. */
export function keepLooking(look: () => unknown, every: number) {
  let missed = false;
  const timer = setInterval(() => {
    missed = !isSeen();
    if (!missed) look();
  }, every);
  effect(() => {
    if (!isSeen() || !missed) return;
    missed = false;
    untracked(() => void look());
  });
  cleanup(() => clearInterval(timer));
}
