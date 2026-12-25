// The app's motion: how long things take, how they ease, and how far they go. Nothing else names a
// duration. All of it is still when the user asks for less motion.
import { LayoutAnimation, reduceMotion, type MotionSpec } from "nsh";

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
