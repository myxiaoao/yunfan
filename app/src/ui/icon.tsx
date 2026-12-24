// The app's icons, from Lucide (ISC license).
import { Image } from "nsh";
import arrowDown from "./icons/arrow-down.svg";
import arrowUp from "./icons/arrow-up.svg";
import check from "./icons/check.svg";
import chevronDown from "./icons/chevron-down.svg";
import chevronRight from "./icons/chevron-right.svg";
import ellipsis from "./icons/ellipsis.svg";

const ICONS = { arrowDown, arrowUp, check, chevronDown, chevronRight, ellipsis };
const SIZE = { sm: "size-3", md: "size-4" };

export type IconName = keyof typeof ICONS;

/** Decoration beside a label: the control that holds it has the name. */
export function Icon(props: { name: IconName; size?: keyof typeof SIZE; class?: string }) {
  return (
    <Image src={ICONS[props.name]} class={`${SIZE[props.size ?? "md"]} ${props.class ?? "tint-muted-foreground"}`} />
  );
}
