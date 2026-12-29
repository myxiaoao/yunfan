// Where people type.
import { split, View, type InputRef, type JSX } from "nsh";
import { Input, ShortcutInput, type InputProps, type ShortcutInputProps } from "nsh/base";
import { SIZE } from "./button";
import { onFind } from "./keys";
import { Label } from "./label";
import { TINT } from "./motion";

/** The frame of what takes text. It shows where the text goes, also to those who came by pointer. */
export const INPUT = `border border-input bg-background/60 focus:border-ring focus:ring-2 focus:ring-ring/40 focus-within:border-ring focus-within:ring-2 focus-within:ring-ring/40 ${SIZE.md} ${TINT}`;

/** What to put in is often said nowhere else, so it reads as well as any other text. */
export const PLACEHOLDER = "placeholder:text-muted-foreground";

/** `class` places it among its neighbours; the look is its own. */
export function TextField(props: InputProps & { accessibilityLabel: string }) {
  const [own, rest] = split(props, ["class"]);
  return (
    <Input
      class={`text-sm text-foreground ${PLACEHOLDER} ${INPUT} ${props.multiline ? "min-h-20 py-1.5" : "py-1"} ${own.class ?? ""}`}
      {...rest}
    />
  );
}

/** Takes the next keys that are pressed. */
export function KeysField(props: ShortcutInputProps & { accessibilityLabel: string }) {
  return (
    <ShortcutInput
      class={`min-w-32 items-center justify-center px-2.5 text-sm text-foreground data-empty:text-muted-foreground ${INPUT}`}
      {...props}
    />
  );
}

/** What Command F goes to. */
export function SearchField(props: { value: string; placeholder: string; onChange: (e: { value: string }) => void }) {
  let input: InputRef | undefined;
  onFind(() => {
    input?.focus();
    input?.setSelection(0, props.value.length);
  });
  return (
    <TextField
      ref={(ref) => (input = ref)}
      testID="search"
      class="flex-1"
      accessibilityLabel={props.placeholder}
      placeholder={props.placeholder}
      value={props.value}
      onChange={props.onChange}
    />
  );
}

/** A control with its label above it, and what to put in it. */
export function Field(props: { title: string; detail?: string; children?: JSX.Element }) {
  return (
    <View class="gap-1">
      <Label>{props.title}</Label>
      <If when={props.detail}>{(detail) => <Label kind="note">{detail()}</Label>}</If>
      {props.children}
    </View>
  );
}
