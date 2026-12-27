// The sizes and colors of text. Pages say what a text is, not how it looks.
import { Text, View, type JSX } from "nsh";

const KIND = {
  /** What the first page says before all else. */
  display: "text-2xl font-semibold text-foreground",
  /** The name of a page, and of what one shows in full. */
  page: "text-base font-semibold text-foreground",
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
  figure: "text-2xl font-semibold text-foreground tabular-nums",
};
const TONE = {
  strong: "text-foreground",
  muted: "text-muted-foreground",
  success: "text-success",
  warning: "text-warning",
  danger: "text-destructive",
  onPopup: "text-popover-foreground",
  onPicture: "text-white",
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

/** A number a card is about, with its unit smaller beside it. */
export function Figure(props: { text: string }) {
  const at = () => props.text.lastIndexOf(" ");
  return (
    <Baseline class="gap-1">
      <Label kind="figure">{at() < 0 ? props.text : props.text.slice(0, at())}</Label>
      <If when={at() >= 0}>
        <Label kind="detail">{props.text.slice(at() + 1)}</Label>
      </If>
    </Baseline>
  );
}

/** Texts of several sizes beside each other, which stand on one line as in print and not each in the middle. What
 * is no text goes beside it. `class` is how far apart they are, and what room they take. */
export function Baseline(props: { class?: string; children?: JSX.Element }) {
  return <View class={`min-w-0 flex-row items-baseline ${props.class ?? "flex-1 gap-3"}`}>{props.children}</View>;
}
