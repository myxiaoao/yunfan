// The speed of the last while as a wave to look at: it says how lively it is, and the number above it how much.

/** Each second counts with this many before it, those in the middle the most, so that a short burst is a swell and no
 * needle. None after it do: what is drawn already must not change its shape as it goes by. */
const BEFORE = 6;
/** Points drawn from one second to the next. */
const FINE = 4;
/** How high still water stands, as a share of all. */
const STILL = 0.12;
/** The least that fills all of the height: what trickles is to look like it. */
const LEAST = 16 * 1024;

function calmed(all: number[]): number[] {
  return all.map((_, i) => {
    let [sum, weights] = [0, 0];
    for (let back = 0; back <= Math.min(BEFORE, i); back++) {
      const weight = Math.sin((Math.PI * (back + 1)) / (BEFORE + 2)) ** 2;
      sum += all[i - back]! * weight;
      weights += weight;
    }
    return sum / weights;
  });
}

/** Between the second and the third of four points, without any corner where one part meets the next. */
const between = (a: number, b: number, c: number, d: number, at: number) =>
  ((1 - at) ** 3 * a +
    (3 * at ** 3 - 6 * at ** 2 + 4) * b +
    (-3 * at ** 3 + 3 * at ** 2 + 3 * at + 1) * c +
    at ** 3 * d) /
  6;

/** How many of `length` seconds are drawn: the first ones lack what was before them, and the ends what is beside
 * them. */
export const drawn = (length: number) => length - 2 * BEFORE - 3;

/** What fills all of the height: by what is drawn alone, and doubled when there is no more room, so that it does not
 * move up and down with every second. */
export function roomFor(all: number[], length: number): number {
  const most = Math.max(0, ...calmed(all).slice(Math.max(0, all.length - drawn(length) - 3)));
  let top = LEAST;
  while (top < most) top *= 2;
  return top;
}

/** Less than in proportion, which lets the small ones be seen beside a large one. */
export const heightOf = (speed: number, top: number) => (speed / top) ** 0.6;

/** The wave, and a slower one behind it, both from 0 to little over 1. `all` are the speeds, up to `length` of them;
 * before those the water is still. */
export function wave(all: number[], length: number): { front: number; back: number }[] {
  const front = calmed(all);
  const back = calmed(front);
  const top = roomFor(all, length);
  const from = all.length - drawn(length) - 3;
  // One more than there are parts, for the end of the last.
  return Array.from({ length: drawn(length) * FINE + 1 }, (_, i) => {
    const second = Math.min(Math.floor(i / FINE), drawn(length) - 1);
    const at = (of: number[]) => {
      const [a, b, c, d] = [0, 1, 2, 3].map((k) => of[from + second + k] ?? 0) as [number, number, number, number];
      return STILL + (1 - STILL) * heightOf(between(a, b, c, d, i / FINE - second), top);
    };
    return { front: at(front), back: at(back) * 1.12 };
  });
}
