// What the user puts in a form, from its opening to its end. Nothing that was typed is lost without asking.
import { signal, type Accessor } from "nsh";
import { confirmDiscard } from "./ui/dialog";

export interface Draft<T> {
  /** What is in the form, or `null` while it is closed. */
  now: Accessor<T | null>;
  /** Opens the form in the place of one that is open, which asks first when something was changed in it. */
  open: (next: T) => Promise<void>;
  change: (part: Partial<T>) => void;
  /** Closes it, after asking when something would be lost; whether it is closed. For Escape, and for the button
   * that opened it. */
  leave: () => Promise<boolean>;
  /** Closes it at once: it was saved, or the user pressed Cancel. */
  close: () => void;
}

/** `nameOf` says what the question is about. `moves` is called right before the form comes or goes. */
export function newDraft<T extends object>(nameOf: (now: T) => string, moves: () => void = () => {}): Draft<T> {
  const now = signal<T | null>(null);
  let opened = "";
  const close = () => {
    if (!now()) return;
    moves();
    now.set(null);
  };
  const leave = async () => {
    const current = now();
    if (current && JSON.stringify(current) !== opened && !(await confirmDiscard(nameOf(current)))) return false;
    close();
    return true;
  };
  return {
    now,
    open: async (next) => {
      if (!(await leave())) return;
      opened = JSON.stringify(next);
      moves();
      now.set(next);
    },
    change: (part) => {
      const current = now();
      if (current) now.set({ ...current, ...part });
    },
    leave,
    close,
  };
}
