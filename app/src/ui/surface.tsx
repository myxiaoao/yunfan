// What holds things together: cards, and groups of settings.
import { View, type JSX, type ViewProps, type ViewRef } from "nsh";
import { Progress } from "nsh/base";
import { Label } from "./label";

/** A frame around what belongs together. `editor` is one that changes something in its place, `solid` one
 * over the window's material, which would show through it. */
export function Card(props: {
  editor?: boolean;
  solid?: boolean;
  /** How what it holds is laid out. */
  class?: string;
  ref?: (view: ViewRef) => void;
  children?: JSX.Element;
}) {
  return (
    <View
      ref={props.ref}
      class={`rounded-lg border border-border ${props.editor ? "bg-muted/40" : ""} ${props.solid ? "bg-background" : ""} ${props.class ?? ""}`}
    >
      {props.children}
    </View>
  );
}

/** What opens under the first row of a page, to put something in. */
export function OpenForm(props: { children?: JSX.Element }) {
  return (
    <Card editor class="p-3">
      {props.children}
    </Card>
  );
}

/** Settings in one frame, each an `Item`, under what they have in common. */
export function Group(props: { title?: string; ref?: (view: ViewRef) => void; children?: JSX.Element }) {
  return (
    <View ref={props.ref} class={props.title ? "gap-1.5 pt-2 first:pt-1" : ""}>
      <If when={props.title}>
        {(title) => (
          <View class="px-3">
            <Label kind="heading" tone="muted">
              {title()}
            </Label>
          </View>
        )}
      </If>
      <Card class="px-3">{props.children}</Card>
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

/** A bar of a chart, `share` of its place long. */
export function Bar(props: { share: number }) {
  return (
    <View class="flex-1">
      <View
        class="h-2 min-w-0.5 rounded-e-sm bg-primary/70"
        style={{ width: `${props.share * 100}%` } satisfies ViewProps["style"]}
      />
    </View>
  );
}
