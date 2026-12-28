// What holds things together: cards, and groups of settings.
import { View, type JSX, type ViewRef } from "nsh";
import { Progress } from "nsh/base";
import { Icon, type IconName } from "./icon";
import { Label } from "./label";

/** A frame around what belongs together, which lies on the water. */
export function Card(props: {
  /** How what it holds is laid out. */
  class?: string;
  ref?: (view: ViewRef) => void;
  children?: JSX.Element;
}) {
  return (
    <View ref={props.ref} class={`rounded-2xl border border-border bg-background ${props.class ?? ""}`}>
      {props.children}
    </View>
  );
}

/** A card about one thing: what that is in small print at its top, with what leads on at the end. */
export function Panel(props: {
  icon: IconName;
  title: string;
  /** Beside the title, as how much of it there is. */
  about?: string;
  end?: JSX.Element;
  /** Lies under all it says. */
  behind?: JSX.Element;
  class?: string;
  children?: JSX.Element;
}) {
  return (
    <Card class={`min-w-0 gap-2 p-4 ${props.class ?? ""}`}>
      {props.behind}
      <View class="h-6 flex-row items-center gap-2">
        <Icon name={props.icon} />
        <Label kind="detail" class="min-w-0 flex-1 truncate">
          {props.title}
        </Label>
        <If when={props.about}>
          {(about) => (
            <Label kind="note" class="tabular-nums">
              {about()}
            </Label>
          )}
        </If>
        {props.end}
      </View>
      {props.children}
    </Card>
  );
}

/** What opens under the first row of a page, to put something in. */
export function OpenForm(props: { children?: JSX.Element }) {
  return <Card class="p-4">{props.children}</Card>;
}

/** Settings in one frame, each an `Item`, under what they have in common. */
export function Group(props: { title?: string; ref?: (view: ViewRef) => void; children?: JSX.Element }) {
  return (
    <View ref={props.ref} class={props.title ? "gap-1.5 pt-2 first:pt-1" : ""}>
      <If when={props.title}>
        {(title) => (
          // In line with the names of the settings, whose card has a border.
          <Label kind="heading" tone="muted" class="mx-px px-4">
            {title()}
          </Label>
        )}
      </If>
      <Card class="px-4">{props.children}</Card>
    </View>
  );
}

/** A setting of a `Group`, with what belongs to it below: a line sets it off from the one above. */
export function Item(props: { children?: JSX.Element }) {
  return <View class="gap-3 border-t border-border py-3 first:border-t-0">{props.children}</View>;
}

/** What a setting is, and its control at the end. */
export function Row(props: {
  title: string;
  /** What belongs to the title and stands right under it. */
  subtitle?: JSX.Element;
  detail?: string;
  children?: JSX.Element;
}) {
  return (
    <View class="flex-row items-center gap-4">
      <View class="flex-1 gap-1">
        <Label kind="title">{props.title}</Label>
        {props.subtitle}
        <If when={props.detail}>{(detail) => <Label kind="detail">{detail()}</Label>}</If>
      </View>
      <View class="flex-row items-center gap-2">{props.children}</View>
    </View>
  );
}

/** How much of an allowance is used, from 0 to 1. `short` when little is left. */
export function Meter(props: { accessibilityLabel: string; share: number; short: boolean }) {
  return (
    <Progress
      accessibilityLabel={props.accessibilityLabel}
      value={props.share * 100}
      trackClass="h-1.5 overflow-hidden rounded-full bg-track"
      indicatorClass={`h-full rounded-full ${props.short ? "bg-warning" : "bg-primary"}`}
    />
  );
}
