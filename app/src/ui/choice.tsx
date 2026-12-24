// On or off, one of a few, and one of several views.
import { Text, View } from "nsh";
import { Radio, RadioGroup, Switch as BaseSwitch, Tab, Tabs as BaseTabs } from "nsh/base";
import { FOCUS_RING, SIZE } from "./button";
import { Icon, type IconName } from "./icon";
import { MOVE, TINT } from "./motion";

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
      class={`rounded-full hover:opacity-90 active:opacity-80 disabled:opacity-50 ${FOCUS_RING}`}
      trackClass={`w-9 rounded-full bg-input p-0.5 checked:bg-primary ${TINT}`}
      thumbClass={`size-4 rounded-full bg-background shadow-sm checked:translate-x-4 ${MOVE}`}
    />
  );
}

interface Choice<T> {
  value: T;
  label: string;
  testID?: string;
}

const LABEL = `text-sm text-muted-foreground group-hover:text-foreground ${TINT}`;

/** A setting with a few values, all in sight. The frame tells it from `Tabs`, which change nothing. */
export function Choices<T>(props: {
  of: Choice<T>[];
  value: T;
  accessibilityLabel: string;
  onChange: (e: { value: T }) => void;
}) {
  const at = () => props.of.findIndex((c) => c.value === props.value);
  return (
    <View class="min-h-8 rounded-lg border border-border p-0.5">
      <RadioGroup
        accessibilityLabel={props.accessibilityLabel}
        axis="horizontal"
        class="grid flex-1 auto-cols-fr grid-flow-col"
      >
        {/* One fill under all of them, which goes to the one chosen. */}
        <View
          class={`absolute inset-y-0 start-0 rounded-md bg-secondary ${MOVE}`}
          style={{ width: `${100 / props.of.length}%`, transform: `translateX(${Math.max(at(), 0) * 100}%)` }}
        />
        <Each of={props.of} key="index">
          {(choice) => (
            <Radio
              testID={choice().testID}
              checked={props.value === choice().value}
              onChange={() => props.onChange({ value: choice().value })}
              class={`group items-center justify-center rounded-md px-3 active:bg-secondary-active/60 ${TINT} ${FOCUS_RING}`}
            >
              <Text class={`group-checked:text-foreground ${LABEL}`}>{choice().label}</Text>
            </Radio>
          )}
        </Each>
      </RadioGroup>
    </View>
  );
}

const TAB = `group flex-row items-center justify-center active:bg-secondary-active/60 ${TINT} ${FOCUS_RING}`;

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
              class={`${TAB} ${SIZE.md}`}
            >
              <Text class={`group-selected:text-foreground ${LABEL}`}>{tab().label}</Text>
            </Tab>
          )}
        </Each>
      </BaseTabs>
    </View>
  );
}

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
      class="min-h-8 flex-row gap-0.5 rounded-lg bg-track p-0.5"
      indicatorClass="inset-y-0.5 rounded-md bg-raised shadow-sm"
    >
      <Each of={props.of} key="index">
        {(tab) => (
          <Tab
            testID={tab().testID}
            selected={props.value === tab().value}
            onPress={() => props.onChange({ value: tab().value })}
            class={`gap-1.5 rounded-md px-3 ${TAB}`}
          >
            <If when={props.icons}>
              <Icon
                name={tab().icon}
                class="tint-muted-foreground group-hover:tint-foreground group-selected:tint-foreground"
              />
            </If>
            <Text class={`group-selected:text-foreground ${LABEL}`}>{tab().label}</Text>
          </Tab>
        )}
      </Each>
    </BaseTabs>
  );
}
