// The app's motion: how long things take, how they ease, and how far they go. Nothing else names a
// duration. All of it is still when the user asks for less motion.
import { createAnimatedValue, Easing, effect, LayoutAnimation, reduceMotion, type MotionSpec } from "nsh";
import { focusedWindow } from "nsh/desktop";

/** Milliseconds, for what is not a class. */
const FAST_MS = 180;
const BASE_MS = 240;

const STILL = "motion-reduce:transition-none";
/** A wash or a color, under the pointer or as a state. */
export const TINT = `transition-colors duration-120 ease-out ${STILL}`;
/** A button that gives way as it is pressed. */
export const PRESS = `transition duration-180 ease-soft active:scale-[0.97] motion-reduce:active:scale-100 ${STILL}`;
/** The same for one that is only an icon, small enough to need more. */
export const PRESS_ICON = `transition duration-180 ease-soft active:scale-95 motion-reduce:active:scale-100 ${STILL}`;
/** A part that moves to another place in its control. */
export const MOVE = `transition-transform duration-240 ease-in-out ${STILL}`;
/** The sails as they are set and taken in: slower than a control, as it is seen and not waited for. */
export const RAISE = `transition duration-700 ease-soft ${STILL}`;
/** The light over the pages, which follows the sails. */
export const DAWN = `transition-opacity duration-1200 ease-in-out ${STILL}`;
/** What pops up: it grows from the corner at its trigger, and leaves faster than it came. */
export const POP = {
  popupClass: `origin-top-right transition duration-240 ease-out ${STILL}`,
  popupStartingClass: "opacity-0 scale-[0.97] -translate-y-1",
  popupEndingClass: "opacity-0 duration-120",
};

/** A card that comes up over the window. */
export const RISE: MotionSpec = {
  duration: BASE_MS,
  easing: "easeOut",
  keyframes: { opacity: [0, 1], translateY: [10, 0], scale: [0.97, 1] },
};
/** A word that takes the place of another. */
export const SWAP: MotionSpec = {
  duration: FAST_MS,
  easing: "easeOut",
  keyframes: { opacity: [0, 1], translateY: [4, 0] },
};
/** What comes into the page by itself, from above. */
export const ARRIVE: MotionSpec = {
  duration: BASE_MS,
  easing: "easeOut",
  keyframes: { opacity: [0, 1], translateY: [-8, 0] },
};

const GLIDE = { type: "easeInEaseOut", property: "opacity" } as const;

/** Lets what the next change moves glide to its place. To be called right before a change the user
 * asked for. */
export function glide() {
  if (!reduceMotion())
    LayoutAnimation.configureNext({ duration: BASE_MS, create: GLIDE, update: GLIDE, delete: GLIDE });
}

/** Enough for what moves this slowly, and less work for the screen. */
const SLOW_HZ = 30;
const SETTLE_MS = 600;

/** Whether what moves by itself may: only while the user is at the window, as it costs power. */
const isWatched = () => focusedWindow() !== null && !reduceMotion();

/** Goes on to the left by `width` each `duration`, over and over, while `when`. It rests where it is, and
 * goes on from there. */
export function drift(when: () => boolean, width: () => number, duration: number) {
  const x = createAnimatedValue(0);
  const goes = () => when() && isWatched();
  const go = async () => {
    const { value } = await x.stop();
    if (!goes()) return;
    const left = 1 + value / width();
    const { finished } = await x.timing(-width(), {
      duration: duration * left,
      easing: Easing.linear,
      frameRate: SLOW_HZ,
    });
    if (finished && goes())
      void x.keyframes([0, -width()], { duration, easing: Easing.linear, iterations: "infinite", frameRate: SLOW_HZ });
  };
  effect(() => void (goes() ? go() : x.stop()));
  return x;
}

/** Lets a picture of the last while flow on to the left by one `step` in `duration`, each time `next` changes:
 * what is new begins outside, at the right. */
export function flow(next: () => unknown, step: () => number, duration: number) {
  const x = createAnimatedValue(0);
  effect(() => {
    next();
    if (isWatched()) void x.keyframes([0, -step()], { duration, easing: Easing.linear, frameRate: SLOW_HZ });
    else x.set(-step());
  });
  return x;
}

/** Sways to both sides of its place by `size`, over and over, while `when`, and settles there after. */
export function sway(when: () => boolean, size: number, duration: number) {
  const value = createAnimatedValue(0);
  const goes = () => when() && isWatched();
  const go = async () => {
    const { finished } = await value.timing(size, {
      duration: duration / 4,
      easing: Easing.out(Easing.sin),
      frameRate: SLOW_HZ,
    });
    // From side to side: a stop at the middle, where it is fastest, would be seen as a jerk.
    if (finished && goes())
      void value.keyframes([size, -size], {
        duration: duration / 2,
        easing: Easing.inOut(Easing.sin),
        iterations: "infinite",
        direction: "alternate",
        frameRate: SLOW_HZ,
      });
  };
  effect(() => {
    if (goes()) void go();
    else void value.timing(0, { duration: SETTLE_MS, frameRate: SLOW_HZ });
  });
  return value;
}
