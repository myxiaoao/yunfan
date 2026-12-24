// Where people type.
import { split, Text, View, type InputRef, type JSX } from "nsh";
import { Combobox as BaseCombobox, Input, type InputProps } from "nsh/base";
import { FOCUS_RING } from "./button";
import { Icon } from "./icon";
import { onFind } from "./keys";
import { POPUP, POPUP_ITEM } from "./menu";

/** `class` places it among its neighbours; the look is its own. */
export function TextField(props: InputProps & { accessibilityLabel: string }) {
  const [own, rest] = split(props, ["class"]);
  return (
    <Input
      class={`rounded-md border border-input px-3 py-1.5 text-sm text-foreground focus:border-ring ${own.class ?? ""}`}
      {...rest}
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
      <Text class="text-sm text-foreground">{props.title}</Text>
      <If when={props.detail}>{(detail) => <Text class="text-xs text-muted-foreground">{detail()}</Text>}</If>
      {props.children}
    </View>
  );
}

/** One of many, found by typing. */
export function Combobox(props: {
  items: { value: string; title: string }[];
  value: string;
  accessibilityLabel: string;
  empty: string;
  placeholder?: string;
  disabled?: boolean;
  testID?: string;
  inputTestID?: string;
  /** Its width among its neighbours. */
  class?: string;
  onChange: (e: { value: string }) => void;
}) {
  return (
    <BaseCombobox
      testID={props.testID}
      inputTestID={props.inputTestID}
      accessibilityLabel={props.accessibilityLabel}
      items={props.items}
      value={[props.value]}
      onChange={({ value }) => props.onChange({ value: value[0] ?? "" })}
      placeholder={props.placeholder}
      disabled={props.disabled}
      align="end"
      offset={4}
      class={`${props.class ?? "w-56"} flex-row items-center rounded-md border border-input px-3 py-1.5 disabled:opacity-50 ${FOCUS_RING}`}
      inputClass="flex-1 text-sm text-foreground"
      popupClass={`max-h-72 ${POPUP}`}
      itemClass={`group ${POPUP_ITEM}`}
      triggerButton={<Icon name="chevronDown" />}
      empty={<Text class="p-3 text-center text-sm text-muted-foreground">{props.empty}</Text>}
      renderItem={(item) => (
        <View class="flex-row items-center gap-3">
          <Text class="flex-1 text-sm text-popover-foreground">{item.title}</Text>
          <Icon name="check" class="tint-popover-foreground opacity-0 group-selected:opacity-100" />
        </View>
      )}
    />
  );
}
