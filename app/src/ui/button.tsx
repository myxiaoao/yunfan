// What people press.
import { Text, type JSX } from "nsh";
import { Button as BaseButton } from "nsh/base";

/** The ring the keyboard's focus shows, the same on every control. */
export const FOCUS_RING = "focus-visible:ring-2 focus-visible:ring-ring";
export const SECONDARY =
  "bg-secondary hover:bg-secondary-hover active:bg-secondary-active aria-expanded:bg-secondary-active";

const SURFACE = {
  primary: "bg-primary hover:bg-primary-hover active:bg-primary-active",
  secondary: SECONDARY,
  danger: "bg-destructive/10 hover:bg-destructive/20 active:bg-destructive/30",
  ghost: "hover:bg-secondary-hover active:bg-secondary-active",
};
const LABEL = {
  primary: "text-primary-foreground",
  secondary: "text-secondary-foreground",
  danger: "text-destructive",
  ghost: "text-foreground",
};
const SIZE = { sm: "px-2 py-1", md: "px-3 py-1.5" };
const TEXT = { sm: "text-xs", md: "text-sm" };

export interface ButtonProps {
  label: string;
  variant?: keyof typeof SURFACE;
  size?: keyof typeof SIZE;
  disabled?: boolean;
  /** Its action runs: it takes no presses until that is done. */
  busy?: boolean;
  /** For a button that shows something in place: whether it does now. */
  expanded?: boolean;
  testID?: string;
  onPress: () => void;
}

export function Button(props: ButtonProps) {
  const variant = () => props.variant ?? "secondary";
  const size = () => props.size ?? "md";
  return (
    <BaseButton
      testID={props.testID}
      disabled={props.disabled || props.busy}
      busy={props.busy}
      expanded={props.expanded}
      onPress={props.onPress}
      class={`rounded-md transition-colors duration-100 disabled:opacity-50 ${FOCUS_RING} ${SURFACE[variant()]} ${SIZE[size()]}`}
    >
      <Text class={`${TEXT[size()]} ${LABEL[variant()]}`}>{props.label}</Text>
    </BaseButton>
  );
}

/** A header that shows and hides what is below it. */
export function Disclosure(props: { expanded: boolean; testID?: string; children?: JSX.Element; onPress: () => void }) {
  return (
    <BaseButton
      testID={props.testID}
      expanded={props.expanded}
      onPress={props.onPress}
      class={`flex-1 flex-row items-center gap-3 rounded-md px-1 py-0.5 transition-colors duration-100 hover:bg-secondary-hover active:bg-secondary-active ${FOCUS_RING}`}
    >
      {props.children}
    </BaseButton>
  );
}

/** One of several things to choose from, which shows more than a label. Disabled, it only informs. A
 * `card` fills its place in a grid, its lines one below the other. */
export function Option(props: {
  selected: boolean;
  disabled?: boolean;
  card?: boolean;
  testID?: string;
  children?: JSX.Element;
  onPress: () => void;
}) {
  return (
    <BaseButton
      testID={props.testID}
      selected={props.selected}
      disabled={props.disabled}
      onPress={props.onPress}
      class={`${props.card ? "min-w-0 gap-1 rounded-lg px-3 py-2" : "flex-row items-center gap-3 rounded-md px-3 py-1.5"} border border-border transition-colors duration-100 hover:bg-secondary-hover active:bg-secondary-active selected:border-primary selected:bg-secondary disabled:border-transparent ${FOCUS_RING}`}
    >
      {props.children}
    </BaseButton>
  );
}
