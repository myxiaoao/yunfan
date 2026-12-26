// How fast the last minute was, second by second.
import type { Snapshot } from "app-native";
import { state } from "./state";

export const RATE_SECONDS = 60;
/** After a longer silence, as without a window, what came before says nothing of now. */
const GAP_MS = 5000;

export interface Rate {
  at: number;
  up: number;
  down: number;
}

const [rates, setRates] = state<Rate[]>([]);
export { rates };

export function noteRate(now: Snapshot) {
  const at = Date.now();
  const before = at - (rates().at(-1)?.at ?? 0) > GAP_MS ? [] : rates().slice(1 - RATE_SECONDS);
  setRates([...before, { at, up: now.uploadRate, down: now.downloadRate }]);
}
