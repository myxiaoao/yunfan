// The app's icons, from Lucide (ISC license).
import { Image } from "nsh";
import check from "./icons/check.svg";
import chevronDown from "./icons/chevron-down.svg";
import ellipsis from "./icons/ellipsis.svg";

const ICONS = { check, chevronDown, ellipsis };

export type IconName = keyof typeof ICONS;

/** Decoration beside a label: the control that holds it has the name. */
export function Icon(props: { name: IconName; class?: string }) {
  return <Image src={ICONS[props.name]} class={`size-4 ${props.class ?? "tint-muted-foreground"}`} />;
}
