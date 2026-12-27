// The way to something, step by step.
import { View } from "nsh";
import { Icon } from "./icon";
import { Label } from "./label";

/** The few steps on the way to something, and which one is next: those before `at` are done. */
export function Steps(props: { of: { name: string; accessibilityLabel: string }[]; at: number }) {
  return (
    <View class="flex-row items-center justify-center gap-2">
      <Each of={props.of} key="index">
        {(step, i) => (
          <>
            <If when={i() > 0}>
              <View class={`h-0.5 w-6 rounded-full ${i() <= props.at ? "bg-primary" : "bg-border"}`} />
            </If>
            <View class="flex-row items-center gap-1.5" accessibilityLabel={step().accessibilityLabel}>
              <View
                class={`size-5 items-center justify-center rounded-full border-[1.5px] ${i() <= props.at ? "border-primary" : "border-border"} ${i() < props.at ? "bg-chosen" : ""}`}
              >
                <If when={i() < props.at} else={<Label kind="note">{String(i() + 1)}</Label>}>
                  <Icon name="check" size="sm" class="tint-primary" />
                </If>
              </View>
              <Label kind="note" tone={i() === props.at ? "strong" : undefined}>
                {step().name}
              </Label>
            </View>
          </>
        )}
      </Each>
    </View>
  );
}
