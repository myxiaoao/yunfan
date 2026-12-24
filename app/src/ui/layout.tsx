// What pages are laid out with.
import { Scroll, Text, View, type JSX } from "nsh";

/** A page that scrolls as a whole. `narrow` keeps what belongs together in reach of the eye in a wide
 * window. */
export function Page(props: { narrow?: boolean; children?: JSX.Element }) {
  return (
    <Scroll class="flex-1" contentClass={`gap-3 px-4 pb-4 ${props.narrow ? "mx-auto w-full max-w-4xl" : ""}`}>
      {props.children}
    </Scroll>
  );
}

/** The name of a group of settings. */
export function Heading(props: { title: string }) {
  return <Text class="pt-2 text-sm font-medium text-muted-foreground">{props.title}</Text>;
}

/** A setting: what it is, and its control at the end. */
export function Row(props: { title: string; detail?: string; children?: JSX.Element }) {
  return (
    <View class="flex-row items-center gap-4 rounded-lg border border-border p-3">
      <View class="flex-1 gap-1">
        <Text class="font-medium text-foreground">{props.title}</Text>
        <If when={props.detail}>{(detail) => <Text class="text-sm text-muted-foreground">{detail()}</Text>}</If>
      </View>
      {props.children}
    </View>
  );
}

/** What went wrong; nothing while `text` is empty. */
export function Problem(props: { text: string }) {
  return <If when={props.text}>{(text) => <Text class="text-sm text-destructive">{text()}</Text>}</If>;
}

/** What a page shows when it has nothing. */
export function Empty(props: { text: string }) {
  return <Text class="p-8 text-center text-sm text-muted-foreground">{props.text}</Text>;
}
