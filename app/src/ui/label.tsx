// The sizes and colors of text. Pages say what a text is, not how it looks.
import { Text, type JSX } from "nsh";

const KIND = {
  /** What a card or a row is about. */
  title: "font-medium text-foreground",
  /** What a group of rows is about. */
  heading: "text-sm font-medium text-foreground",
  body: "text-sm text-foreground",
  /** What explains a title, or stands beside it. */
  detail: "text-sm text-muted-foreground",
  /** Small print: sources, times and counts. */
  note: "text-xs text-muted-foreground",
  /** A number a page is about. */
  figure: "text-xl font-medium text-foreground tabular-nums",
};
const TONE = {
  strong: "text-foreground",
  muted: "text-muted-foreground",
  success: "text-success",
  warning: "text-warning",
  danger: "text-destructive",
  onPopup: "text-popover-foreground",
};

export interface LabelLook {
  kind?: keyof typeof KIND;
  /** Another color than its kind has. */
  tone?: keyof typeof TONE;
  /** Its place among its neighbours, and whether it is cut, selected or in digits of one width. */
  class?: string;
}

export const labelClass = (look: LabelLook) =>
  `${KIND[look.kind ?? "body"]} ${look.tone ? TONE[look.tone] : ""} ${look.class ?? ""}`;

/** `live` is one that appears or changes as the answer to what the user did: the screen reader says it. */
export function Label(props: LabelLook & { testID?: string; live?: boolean; children?: JSX.Element }) {
  return (
    <Text
      testID={props.testID}
      role={props.kind === "heading" ? "header" : undefined}
      accessibilityLiveRegion={props.live ? "polite" : undefined}
      class={labelClass(props)}
    >
      {props.children}
    </Text>
  );
}
