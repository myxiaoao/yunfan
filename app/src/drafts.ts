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
  /** Saves what is in the form with `action`, which tells whether that worked, and closes it then. What the user does
   * meanwhile stays: another form, and what they typed on. `after` gives what is another by then for a form that goes
   * on, as the name by which the next change finds it, or `null` when it cannot go on. Whether it was saved. */
  save: (action: (sent: T) => Promise<boolean>, after?: (sent: T) => Partial<T> | null) => Promise<boolean>;
  /** Closes it at once: the user pressed Cancel, or what it is about is gone. */
  close: () => void;
}

/** Remembers what `now` gives, and tells later whether it still does: what was typed while something was saved is not
 * to go with it. */
export function remember(now: () => unknown): () => boolean {
  const before = JSON.stringify(now());
  return () => JSON.stringify(now()) === before;
}

/** `nameOf` says what the question is about. `moves` is called right before the form comes or goes. */
export function newDraft<T extends object>(nameOf: (now: T) => string, moves: () => void = () => {}): Draft<T> {
  const now = signal<T | null>(null);
  let opened = "";
  /** Counts the forms, as another can be open once one is saved. */
  let count = 0;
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
      count++;
      moves();
      now.set(next);
    },
    change: (part) => {
      const current = now();
      if (current) now.set({ ...current, ...part });
    },
    leave,
    save: async (action, after = () => ({})) => {
      const [sent, form, isSame] = [now(), count, remember(now)];
      if (!sent || !(await action(sent))) return false;
      const current = now();
      if (!current || form !== count) return true;
      const others = isSame() ? null : after(sent);
      if (!others) {
        close();
        return true;
      }
      opened = JSON.stringify({ ...sent, ...others });
      now.set({ ...current, ...others });
      return true;
    },
    close,
  };
}
