// On or off, one of a few, and one of several views.
import { Text, View } from "nsh";
import { Radio, RadioGroup, Switch as BaseSwitch, Tab, Tabs as BaseTabs } from "nsh/base";
import { FOCUS_RING } from "./button";
import { Icon, type IconName } from "./icon";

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

/** Which view shows below. */
export function Tabs<T>(props: {
  of: Choice<T>[];
  value: T;
  accessibilityLabel: string;
  onChange: (e: { value: T }) => void;
}) {
  return (
    <View class="flex-row">
      <BaseTabs
        accessibilityLabel={props.accessibilityLabel}
        class="flex-row gap-1"
        indicatorClass="inset-y-0 rounded-md bg-secondary"
      >
        <Each of={props.of} key="index">
          {(tab) => (
            <Tab
              testID={tab().testID}
              selected={props.value === tab().value}
              onPress={() => props.onChange({ value: tab().value })}
              class={`group rounded-md px-2 py-1 ${FOCUS_RING}`}
            >
              <Text class={`text-xs ${TAB_LABEL}`}>{tab().label}</Text>
            </Tab>
          )}
        </Each>
      </BaseTabs>
    </View>
  );
}

const TAB_LABEL = "text-muted-foreground group-hover:text-foreground group-selected:text-foreground";

/** The pages of the window: a bar with the one in sight raised from it. */
export function PageTabs<T>(props: {
  of: (Choice<T> & { icon: IconName })[];
  value: T;
  /** Whether there is room for more than the names. */
  icons: boolean;
  onChange: (e: { value: T }) => void;
}) {
  return (
    <BaseTabs
      accessibilityLabel="页面"
      class="flex-row gap-0.5 rounded-lg bg-track p-1"
      indicatorClass="inset-y-1 rounded-md bg-raised shadow-sm"
    >
      <Each of={props.of} key="index">
        {(tab) => (
          <Tab
            testID={tab().testID}
            selected={props.value === tab().value}
            onPress={() => props.onChange({ value: tab().value })}
            class={`group flex-row items-center gap-1.5 rounded-md px-3 py-1 ${FOCUS_RING}`}
          >
            <If when={props.icons}>
              <Icon
                name={tab().icon}
                class="tint-muted-foreground group-hover:tint-foreground group-selected:tint-foreground"
              />
            </If>
            <Text class={`text-sm ${TAB_LABEL}`}>{tab().label}</Text>
          </Tab>
        )}
      </Each>
    </BaseTabs>
  );
}
