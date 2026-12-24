// On or off, one of a few, and one of several views.
import { Text, View } from "nsh";
import { Radio, RadioGroup, Switch as BaseSwitch, Tab, Tabs as BaseTabs } from "nsh/base";
import { FOCUS_RING } from "./button";

export function Switch(props: {
  checked: boolean;
  accessibilityLabel: string;
  disabled?: boolean;
  testID?: string;
  onChange: (e: { checked: boolean }) => void;
}) {
  return (
    <BaseSwitch
      testID={props.testID}
      accessibilityLabel={props.accessibilityLabel}
      checked={props.checked}
      disabled={props.disabled}
      onChange={props.onChange}
      class={`rounded-full disabled:opacity-50 ${FOCUS_RING}`}
      trackClass="w-9 rounded-full bg-input p-0.5 transition-colors checked:bg-primary"
      thumbClass="size-4 rounded-full bg-background shadow-sm transition-transform motion-reduce:transition-none checked:translate-x-4"
    />
  );
}

interface Choice<T> {
  value: T;
  label: string;
  testID?: string;
}

const PILL = `group rounded-md px-2 py-1 transition-colors duration-100 hover:bg-secondary-hover active:bg-secondary-active ${FOCUS_RING}`;
const PILL_LABEL = "text-xs text-muted-foreground";

/** A setting with a few values, all in sight. The frame tells it from `Tabs`, which change nothing. */
export function Choices<T>(props: {
  of: Choice<T>[];
  value: T;
  accessibilityLabel: string;
  onChange: (e: { value: T }) => void;
}) {
  return (
    <RadioGroup
      accessibilityLabel={props.accessibilityLabel}
      axis="horizontal"
      class="flex-row gap-0.5 rounded-lg border border-border p-0.5"
    >
      <Each of={props.of} key="index">
        {(choice) => (
          <Radio
            testID={choice().testID}
            checked={props.value === choice().value}
            onChange={() => props.onChange({ value: choice().value })}
            class={`checked:bg-secondary ${PILL}`}
          >
            <Text class={`group-checked:text-foreground ${PILL_LABEL}`}>{choice().label}</Text>
          </Radio>
        )}
      </Each>
    </RadioGroup>
  );
}

/** Which view shows below. `"lg"` is for the pages of the window. */
export function Tabs<T>(props: {
  of: Choice<T>[];
  value: T;
  accessibilityLabel: string;
  size?: "sm" | "lg";
  onChange: (e: { value: T }) => void;
}) {
  const isLarge = () => props.size === "lg";
  return (
    <View class="flex-row">
      <BaseTabs
        accessibilityLabel={props.accessibilityLabel}
        class={isLarge() ? "flex-row gap-1 rounded-lg bg-muted p-1" : "flex-row gap-1"}
        indicatorClass={isLarge() ? "inset-y-1 rounded-md bg-background" : "inset-y-0 rounded-md bg-secondary"}
      >
        <Each of={props.of} key="index">
          {(tab) => (
            <Tab
              testID={tab().testID}
              selected={props.value === tab().value}
              onPress={() => props.onChange({ value: tab().value })}
              class={`group rounded-md ${FOCUS_RING} ${isLarge() ? "px-4 py-1.5" : "px-2 py-1"}`}
            >
              <Text
                class={`text-muted-foreground group-hover:text-foreground group-selected:text-foreground ${isLarge() ? "text-sm" : "text-xs"}`}
              >
                {tab().label}
              </Text>
            </Tab>
          )}
        </Each>
      </BaseTabs>
    </View>
  );
}
