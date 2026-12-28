// What people press.
import { createMotion, effect, Text, View, type ContextMenuEvent, type JSX } from "nsh";
import { Button as BaseButton, Toggle, ToggleGroup } from "nsh/base";
import { Hint } from "./clipped";
import { Icon, type IconName } from "./icon";
import { Baseline } from "./label";
import { PRESS, PRESS_ICON, SWAP, TINT } from "./motion";

/** The ring the keyboard's focus shows, the same on every control. */
export const FOCUS_RING = "focus-visible:ring-2 focus-visible:ring-ring";
/** The washes of a control that has no surface of its own at rest. */
export const QUIET = "hover:bg-secondary-hover active:bg-secondary-active aria-expanded:bg-secondary-active";

export const SURFACE = {
  primary: "bg-primary hover:bg-primary-hover active:bg-primary-active",
  secondary: "bg-secondary hover:bg-secondary-hover active:bg-secondary-active aria-expanded:bg-secondary-active",
  danger: "bg-destructive/10 hover:bg-destructive/20 active:bg-destructive/30",
  ghost: QUIET,
  /** Over a picture. */
  light: "bg-white/90 hover:bg-white active:bg-white/80",
};
const LABEL = {
  primary: "text-primary-foreground",
  secondary: "text-secondary-foreground",
  danger: "text-destructive",
  ghost: "text-foreground",
  light: "text-deep",
};
const SPINNER = {
  primary: "tint-primary-foreground",
  secondary: "tint-secondary-foreground",
  danger: "tint-destructive",
  ghost: "tint-foreground",
  light: "tint-deep",
};
/** Those of a control that takes no presses now. It is not faded: the text stays as easy to read as any. */
export const OFF = { surface: "bg-muted", text: "text-muted-foreground" };
/** The height, the padding and the corners of every control of a size. They grow with the text. */
export const SIZE = { sm: "min-h-6 rounded-md px-2", md: "min-h-8 rounded-md px-3" };
const TEXT = { sm: "text-xs", md: "text-sm" };

export interface ButtonProps {
  label: string;
  variant?: keyof typeof SURFACE;
  size?: keyof typeof SIZE;
  disabled?: boolean;
  /** Its action runs: it turns, keeps its size, and takes no presses until that is done. */
  busy?: boolean;
  /** For a button that shows something in place: whether it does now. */
  expanded?: boolean;
  /** Its name for the screen reader, where several of one label stand in a list. */
  accessibilityLabel?: string;
  testID?: string;
  onPress: () => void;
}

export function Button(props: ButtonProps) {
  const variant = () => props.variant ?? "secondary";
  const size = () => props.size ?? "md";
  /** One that is busy keeps its look, as it soon takes presses again. */
  const isOff = () => !!props.disabled && !props.busy;
  const surface = () => (isOff() ? (variant() === "ghost" ? "" : OFF.surface) : SURFACE[variant()]);
  return (
    <BaseButton
      testID={props.testID}
      accessibilityLabel={props.accessibilityLabel ?? props.label}
      disabled={props.disabled || props.busy}
      busy={props.busy}
      expanded={props.expanded}
      onPress={props.onPress}
      class={`items-center justify-center ${PRESS} ${FOCUS_RING} ${surface()} ${SIZE[size()]}`}
    >
      <View class={props.busy ? "opacity-0" : ""}>
        <Changing text={props.label} class={`${TEXT[size()]} ${isOff() ? OFF.text : LABEL[variant()]}`} />
      </View>
      <If when={props.busy}>
        <View class="absolute inset-0 items-center justify-center">
          <Icon name="loader" class={`animate-spin motion-reduce:animate-none ${SPINNER[variant()]}`} />
        </View>
      </If>
    </BaseButton>
  );
}

/** An action that is an icon alone, whose name the pointer resting on it shows. */
export function IconButton(props: {
  icon: IconName;
  label: string;
  /** Without a surface at rest, beside text it belongs to. */
  quiet?: boolean;
  /** No higher than a line of small print. */
  small?: boolean;
  disabled?: boolean;
  /** Its action runs: it turns, and takes no presses until that is done. */
  busy?: boolean;
  testID?: string;
  onPress: () => void;
}) {
  const isOff = () => !!props.disabled && !props.busy;
  const surface = () => (isOff() ? (props.quiet ? "" : OFF.surface) : props.quiet ? SURFACE.ghost : SURFACE.secondary);
  const tint = () =>
    props.quiet
      ? isOff()
        ? "tint-input"
        : "tint-muted-foreground"
      : isOff()
        ? "tint-muted-foreground"
        : "tint-secondary-foreground";
  return (
    <BaseButton
      testID={props.testID}
      accessibilityLabel={props.label}
      tooltip={<Hint text={props.label} />}
      disabled={props.disabled || props.busy}
      busy={props.busy}
      onPress={props.onPress}
      class={`${props.small ? "size-4 rounded-sm" : "size-8 rounded-md"} items-center justify-center ${PRESS_ICON} ${FOCUS_RING} ${surface()}`}
    >
      <Icon
        name={props.busy ? "loader" : props.icon}
        size={props.small ? "sm" : "md"}
        class={`${props.busy ? "animate-spin motion-reduce:animate-none" : ""} ${tint()}`}
      />
    </BaseButton>
  );
}

/** A word that comes up into place when it takes that of another. */
function Changing(props: { text: string; class: string }) {
  const motion = createMotion();
  let shown = "";
  effect(() => {
    const next = props.text;
    if (shown && shown !== next) void motion.play(SWAP);
    shown = next;
  });
  return (
    <Text class={props.class} style={motion.style}>
      {props.text}
    </Text>
  );
}

/** A header that shows and hides what is below it. */
export function Disclosure(props: { expanded: boolean; testID?: string; children?: JSX.Element; onPress: () => void }) {
  return (
    <BaseButton
      testID={props.testID}
      expanded={props.expanded}
      onPress={props.onPress}
      class={`min-h-6 flex-1 flex-row items-center gap-3 rounded-md px-1 hover:bg-secondary-hover active:bg-secondary-active ${TINT} ${FOCUS_RING}`}
    >
      <Icon name="chevronRight" turned={props.expanded} />
      <Baseline>{props.children}</Baseline>
    </BaseButton>
  );
}

/** The wash of the pointer reaches past what it is on, which stays in line with what is around. */
export const WASH = "-mx-1.5 rounded-md px-1.5";

/** Lines that lead to where they are changed. */
export function Tile(props: {
  accessibilityLabel: string;
  testID?: string;
  /** How what it holds is laid out. */
  class?: string;
  children?: JSX.Element;
  onPress: () => void;
}) {
  return (
    <BaseButton
      testID={props.testID}
      accessibilityLabel={props.accessibilityLabel}
      onPress={props.onPress}
      class={`${WASH} ${QUIET} ${TINT} ${FOCUS_RING} ${props.class ?? ""}`}
    >
      {props.children}
    </BaseButton>
  );
}

/** Holds the `Option`s of one choice: the keyboard gets to them in one step, and the arrow keys move
 * among them. `cards` lays them out in a grid. */
export function Options(props: {
  accessibilityLabel: string;
  disabled?: boolean;
  cards?: boolean;
  children?: JSX.Element;
}) {
  return (
    <ToggleGroup
      accessibilityLabel={props.accessibilityLabel}
      disabled={props.disabled}
      class={props.cards ? "grid grid-cols-[repeat(auto-fill,minmax(190px,1fr))] gap-2" : "flex-row flex-wrap gap-2"}
    >
      {props.children}
    </ToggleGroup>
  );
}

/** Among `cards`: what those after it have in common, on a line of its own. */
export function CardsTitle(props: { children?: JSX.Element }) {
  return <View class="col-span-full flex-row items-center gap-2 pt-2 first:pt-0">{props.children}</View>;
}

/** One of several things to choose from, which shows more than a label. Disabled, it only informs. A
 * `card` fills its place in a grid, its lines one below the other. */
export function Option(props: {
  selected: boolean;
  disabled?: boolean;
  card?: boolean;
  /** For the screen reader, what the title above it says. */
  accessibilityDescription?: string;
  onContextMenu?: (e: ContextMenuEvent) => void;
  testID?: string;
  children?: JSX.Element;
  onPress: () => void;
}) {
  return (
    <Toggle
      testID={props.testID}
      onContextMenu={props.onContextMenu}
      accessibilityDescription={props.accessibilityDescription}
      pressed={props.selected}
      disabled={props.disabled}
      onChange={props.onPress}
      class={`group rounded-md border border-border bg-background px-3 hover:bg-secondary-hover active:bg-secondary-active aria-pressed:border-primary aria-pressed:bg-chosen disabled:border-transparent ${props.card ? "min-w-0 gap-1 py-2" : "min-h-8 flex-row items-center gap-3"} ${TINT} ${FOCUS_RING}`}
    >
      {props.children}
    </Toggle>
  );
}

/** Holds the `Entry`s of a list that shows one of them in full beside it. */
export function Entries(props: { accessibilityLabel: string; children?: JSX.Element }) {
  return (
    <ToggleGroup accessibilityLabel={props.accessibilityLabel} class="gap-0.5">
      {props.children}
    </ToggleGroup>
  );
}

/** One of them, its lines one below the other. */
export function Entry(props: {
  selected: boolean;
  onContextMenu?: (e: ContextMenuEvent) => void;
  testID?: string;
  children?: JSX.Element;
  onPress: () => void;
}) {
  return (
    <Toggle
      testID={props.testID}
      onContextMenu={props.onContextMenu}
      pressed={props.selected}
      onChange={props.onPress}
      class={`min-w-0 gap-0.5 rounded-md px-2 py-2 hover:bg-secondary-hover active:bg-secondary-active aria-pressed:bg-chosen ${TINT} ${FOCUS_RING}`}
    >
      {props.children}
    </Toggle>
  );
}

/** The mark of the `Option` that is chosen. It keeps its place in the others. */
export function ChosenMark() {
  return <Icon name="check" class={`tint-primary opacity-0 group-aria-pressed:opacity-100`} />;
}
