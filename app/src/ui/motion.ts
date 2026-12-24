// Motion that shows where things went. Without it the user asked for less motion.
import { LayoutAnimation, reduceMotion } from "nsh";

const MOVE = { type: "easeOut", property: "opacity" } as const;

/** Lets what the next change moves glide to its place. To be called right before the change. */
export function glide() {
  if (!reduceMotion()) LayoutAnimation.configureNext({ duration: 180, create: MOVE, update: MOVE, delete: MOVE });
}
