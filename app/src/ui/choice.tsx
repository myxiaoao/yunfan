// On or off, one of a few, and one of several views.
import { Text, View } from "nsh";
import { Radio, RadioGroup, Switch as BaseSwitch, Tab, Tabs as BaseTabs } from "nsh/base";
import { FOCUS_RING, SIZE } from "./button";
import { Hint } from "./clipped";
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

/** Which view shows below. A line marks it, as a fill would make it one more of the buttons beside it. */
export function Tabs<T>(props: {
  /** `attention` is what needs the user there, or empty. */
  of: (Choice<T> & { attention?: string })[];
  value: T;
  accessibilityLabel: string;
  onChange: (e: { value: T }) => void;
}) {
  return (
    <View class="flex-row">
      <BaseTabs
        accessibilityLabel={props.accessibilityLabel}
        class="flex-row gap-1"
        indicatorClass="bottom-0 h-0.5 rounded-full bg-foreground"
      >
        <Each of={props.of} key="index">
          {(tab) => (
            <Tab
              testID={tab().testID}
              selected={props.value === tab().value}
              accessibilityDescription={tab().attention || undefined}
              tooltip={<Hint text={tab().attention ?? ""} />}
              onPress={() => props.onChange({ value: tab().value })}
              class={`${TAB} ${SIZE.md}`}
            >
              <Text class={`group-selected:font-medium group-selected:text-foreground ${LABEL}`}>{tab().label}</Text>
              <If when={tab().attention}>
                <View class="absolute end-1 top-1.5 size-1.5 rounded-full bg-warning" />
              </If>
            </Tab>
          )}
        </Each>
      </BaseTabs>
    </View>
  );
}

/** The pages of the window, down its side. `compact` has the names under the icons. */
export function NavTabs<T>(props: {
  /** `attention` is what needs the user there, or empty. `apart` is one that begins another kind. */
  of: (Choice<T> & { icon: IconName; attention?: string; apart?: boolean })[];
  value: T;
  compact: boolean;
  accessibilityLabel: string;
  onChange: (e: { value: T }) => void;
}) {
  return (
    <BaseTabs
      accessibilityLabel={props.accessibilityLabel}
      orientation="vertical"
      class="gap-0.5"
      indicatorClass="inset-x-0 rounded-md bg-foreground/10"
    >
      <Each of={props.of} key="index">
        {(tab) => (
          <Tab
            testID={tab().testID}
            selected={props.value === tab().value}
            accessibilityDescription={tab().attention || undefined}
            tooltip={<Hint text={tab().attention ?? ""} />}
            onPress={() => props.onChange({ value: tab().value })}
            class={`group items-center rounded-md px-2 hover:bg-foreground/5 active:bg-foreground/15 ${props.compact ? "gap-0.5 py-1.5" : `min-h-8 flex-row gap-2 ${tab().apart ? "mt-2.5" : ""}`} ${TINT} ${FOCUS_RING}`}
          >
            <Icon name={tab().icon} class="tint-muted-foreground group-selected:tint-foreground" />
            <Text class={`text-foreground ${props.compact ? "text-xs" : "text-sm"} group-selected:font-medium`}>
              {tab().label}
            </Text>
            <If when={tab().attention}>
              <View class={`absolute end-2 size-1.5 rounded-full bg-warning ${props.compact ? "top-2" : ""}`} />
            </If>
          </Tab>
        )}
      </Each>
    </BaseTabs>
  );
}
