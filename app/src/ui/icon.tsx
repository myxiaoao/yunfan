// The app's icons, from Lucide (ISC license).
import { Image } from "nsh";
import activity from "./icons/activity.svg";
import anchor from "./icons/anchor.svg";
import arrowDown from "./icons/arrow-down.svg";
import arrowLeftRight from "./icons/arrow-left-right.svg";
import arrowUp from "./icons/arrow-up.svg";
import check from "./icons/check.svg";
import chartColumn from "./icons/chart-column.svg";
import chevronDown from "./icons/chevron-down.svg";
import chevronRight from "./icons/chevron-right.svg";
import circleCheck from "./icons/circle-check.svg";
import compass from "./icons/compass.svg";
import ellipsis from "./icons/ellipsis.svg";
import globe from "./icons/globe.svg";
import grip from "./icons/grip-vertical.svg";
import laptop from "./icons/laptop.svg";
import loader from "./icons/loader-circle.svg";
import memory from "./icons/memory-stick.svg";
import panelLeft from "./icons/panel-left.svg";
import restart from "./icons/rotate-cw.svg";
import route from "./icons/route.svg";
import rss from "./icons/rss.svg";
import scrollText from "./icons/scroll-text.svg";
import shield from "./icons/shield.svg";
import shipWheel from "./icons/ship-wheel.svg";
import x from "./icons/x.svg";
import { MOVE } from "./motion";

export const ICONS = {
  activity,
  anchor,
  arrowDown,
  arrowLeftRight,
  arrowUp,
  chartColumn,
  check,
  chevronDown,
  chevronRight,
  circleCheck,
  compass,
  ellipsis,
  globe,
  grip,
  laptop,
  loader,
  memory,
  panelLeft,
  restart,
  route,
  rss,
  scrollText,
  shield,
  shipWheel,
  x,
};
const SIZE = { sm: "size-3", md: "size-4" };

export type IconName = keyof typeof ICONS;

/** Decoration beside a label: the control that holds it has the name. */
export function Icon(props: {
  name: IconName;
  size?: keyof typeof SIZE;
  /** Whether it stands a quarter turn on, as the chevron of something open. */
  turned?: boolean;
  class?: string;
}) {
  return (
    <Image
      src={ICONS[props.name]}
      class={`${SIZE[props.size ?? "md"]} ${MOVE} ${props.turned ? "rotate-90" : ""} ${props.class ?? "tint-muted-foreground"}`}
    />
  );
}
