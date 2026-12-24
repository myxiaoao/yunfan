// What holds things together: cards, and groups of settings.
import { View, type JSX, type ViewProps } from "nsh";
import { Label } from "./label";

/** A frame around what belongs together. `editor` is one that changes something in its place. */
export function Card(props: {
  editor?: boolean;
  /** How what it holds is laid out. */
  class?: string;
  children?: JSX.Element;
}) {
  return (
    <View class={`rounded-lg border border-border ${props.editor ? "bg-muted/40" : ""} ${props.class ?? ""}`}>
      {props.children}
    </View>
  );
}

/** Settings in one frame, each an `Item`. */
export function Group(props: { children?: JSX.Element }) {
  return <Card class="px-3">{props.children}</Card>;
}

/** A setting of a `Group`, with what belongs to it below: a line sets it off from the one above. */
export function Item(props: { children?: JSX.Element }) {
  return <View class="gap-3 border-t border-border py-3 first:border-t-0">{props.children}</View>;
}

/** What a setting is, and its control at the end. */
export function Row(props: { title: string; detail?: string; children?: JSX.Element }) {
  return (
    <View class="flex-row items-center gap-4">
      <View class="flex-1 gap-1">
        <Label kind="title">{props.title}</Label>
        <If when={props.detail}>{(detail) => <Label kind="detail">{detail()}</Label>}</If>
      </View>
      <View class="flex-row items-center gap-2">{props.children}</View>
    </View>
  );
}

/** A bar of a chart, `share` of its place long. */
export function Bar(props: { share: number }) {
  return (
    <View class="flex-1">
      <View
        class="h-2 min-w-0.5 rounded-e-sm bg-muted-foreground"
        style={{ width: `${props.share * 100}%` } satisfies ViewProps["style"]}
      />
    </View>
  );
}
