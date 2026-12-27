// One value of a few, in a list at the control, and one of many, found by typing.
import { Text, View } from "nsh";
import { Combobox as BaseCombobox, Select as BaseSelect } from "nsh/base";
import { FOCUS_RING, OFF, SIZE, SURFACE } from "./button";
import { INPUT, PLACEHOLDER } from "./field";
import { Icon } from "./icon";
import { POPUP, POPUP_ITEM } from "./menu";
import { POP, PRESS } from "./motion";

/** What both lists share. */
const LIST = { offset: 4, ...POP, itemClass: `group ${POPUP_ITEM}` };

export function Select<T>(props: {
  of: { value: T; label: string }[];
  value: T;
  accessibilityLabel: string;
  /** What it says for a value that is not among them. */
  other?: string;
  /** In a row of many, where a filled control on each would drown what they are about. */
  quiet?: boolean;
  /** For something that does not count for now. */
  muted?: boolean;
  disabled?: boolean;
  /** Takes the room its neighbours leave. */
  fill?: boolean;
  /** The side of the window it stands at, from which its list opens (the end). */
  align?: "start" | "end";
  testID?: string;
  onChange: (e: { value: T }) => void;
}) {
  const at = () => props.of.findIndex((o) => o.value === props.value);
  const label = () => props.of[at()]?.label ?? props.other ?? "";
  const surface = () =>
    props.quiet ? (props.disabled ? "" : SURFACE.ghost) : props.disabled ? OFF.surface : SURFACE.secondary;
  return (
    <BaseSelect
      {...LIST}
      cover={false}
      class={props.fill ? "flex-1" : undefined}
      align={props.align ?? "end"}
      popupClass={`${POPUP} ${POP.popupClass} ${props.align === "start" ? "origin-top-left" : ""}`}
      accessibilityLabel={props.accessibilityLabel}
      disabled={props.disabled}
      items={props.of.map((o, i) => ({ value: String(i), title: o.label }))}
      value={at() < 0 ? null : String(at())}
      placeholder={label()}
      onChange={({ value }) => value != null && props.onChange({ value: props.of[Number(value)]!.value })}
      renderItem={(item) => <Entry title={item.title} />}
      trigger={
        <View
          testID={props.testID}
          class={`flex-row items-center gap-1 ${surface()} ${SIZE.md} pe-2 ${PRESS} ${FOCUS_RING}`}
        >
          <Text class={`grow text-sm ${props.muted || props.disabled ? OFF.text : "text-secondary-foreground"}`}>
            {label()}
          </Text>
          <Icon name="chevronDown" />
        </View>
      }
    />
  );
}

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
      {...LIST}
      align="end"
      testID={props.testID}
      inputTestID={props.inputTestID}
      accessibilityLabel={props.accessibilityLabel}
      items={props.items}
      value={[props.value]}
      onChange={({ value }) => props.onChange({ value: value[0] ?? "" })}
      placeholder={props.placeholder}
      disabled={props.disabled}
      class={`flex-row items-center ${INPUT} ${props.class ?? "w-56"}`}
      inputClass={`flex-1 text-sm ${props.disabled ? OFF.text : "text-foreground"} ${PLACEHOLDER}`}
      popupClass={`max-h-72 ${POPUP} ${POP.popupClass}`}
      triggerButton={<Icon name="chevronDown" />}
      empty={<Text class="p-3 text-center text-sm text-muted-foreground">{props.empty}</Text>}
      renderItem={(item) => <Entry title={item.title} />}
    />
  );
}

function Entry(props: { title: string }) {
  return (
    <View class="flex-row items-center gap-3">
      <Text class="flex-1 text-sm text-popover-foreground">{props.title}</Text>
      <Icon name="check" class="tint-popover-foreground opacity-0 group-selected:opacity-100" />
    </View>
  );
}
