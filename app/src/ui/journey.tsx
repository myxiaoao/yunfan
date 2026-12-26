// A way from one end to the other, with what there is to know at each stop.
import { Scroll, View } from "nsh";
import { Button } from "./button";
import { Icon, type IconName } from "./icon";
import { Label } from "./label";

export interface Stop {
  icon: IconName;
  /** What kind of stop it is. */
  kind: string;
  name: string;
  /** What else there is to know, a thing to a line. */
  facts: string[];
  /** Whether the way ended here. */
  isBroken?: boolean;
  /** Where more of it is. */
  action?: { testID: string; label: string; onPress: () => void };
}

export function Journey(props: { of: Stop[] }) {
  return (
    // In a low window it gives way to what is below it.
    <Scroll class="min-h-0 shrink">
      <Each of={props.of} key="index">
        {(stop, i) => (
          <View class="flex-row gap-3">
            <View class="items-center">
              <View
                class={`size-7 items-center justify-center rounded-full ${stop().isBroken ? "bg-alert" : "bg-secondary"}`}
              >
                <Icon name={stop().isBroken ? "x" : stop().icon} size="sm" />
              </View>
              <If when={i() < props.of.length - 1}>
                <View class="w-px flex-1 bg-border" />
              </If>
            </View>
            <View class={`flex-1 gap-0.5 pt-1 ${i() < props.of.length - 1 ? "pb-4" : ""}`}>
              <View class="flex-row gap-3">
                <Label class="flex-1 select-text" kind="title" tone={stop().isBroken ? "danger" : undefined}>
                  {stop().name}
                </Label>
                <Label kind="note">{stop().kind}</Label>
              </View>
              <Each of={stop().facts.filter((f) => f !== "")} key="index">
                {(fact) => (
                  <Label kind="note" class="select-text">
                    {fact()}
                  </Label>
                )}
              </Each>
              <If when={stop().action}>
                {(action) => (
                  <View class="flex-row">
                    <Button
                      size="sm"
                      testID={action().testID}
                      label={action().label}
                      onPress={() => action().onPress()}
                    />
                  </View>
                )}
              </If>
            </View>
          </View>
        )}
      </Each>
    </Scroll>
  );
}
