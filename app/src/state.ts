import { signal, type Accessor } from "nsh";

/** State that other modules follow and only its own changes: what reads it, and what sets it. */
export function state<T>(initial: T): [Accessor<T>, (next: T) => void] {
  const value = signal(initial);
  return [value, value.set];
}
