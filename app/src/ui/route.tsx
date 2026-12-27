// The way traffic takes, from this Mac to where it comes out, one stop after the other.
import { View } from "nsh";
import { Tile } from "./button";
import { Clipped } from "./clipped";
import { Icon, type IconName } from "./icon";
import { Label } from "./label";
import { TINT } from "./motion";

export interface Stop {
  icon: IconName;
  /** What it is, above its name. */
  kind: string;
  name: string;
  detail?: string;
  testID?: string;
  accessibilityLabel?: string;
  onPress?: () => void;
}

/** `node` is a way through a node, `direct` one around it, and `off` one that nothing takes. */
export type RouteTone = "node" | "direct" | "warning" | "danger" | "off";

const LINE: Record<RouteTone, string> = {
  node: "bg-primary",
  direct: "bg-direct",
  warning: "bg-warning",
  danger: "bg-destructive",
  off: "bg-border",
};
const STOP: Record<RouteTone, { frame: string; icon: string }> = {
  node: { frame: "border-primary bg-chosen", icon: "tint-primary" },
  direct: { frame: "border-direct bg-secondary", icon: "tint-foreground" },
  warning: { frame: "border-warning", icon: "tint-warning" },
  danger: { frame: "border-destructive", icon: "tint-destructive" },
  off: { frame: "border-border", icon: "tint-muted-foreground" },
};

export function Route(props: { of: Stop[]; tone: RouteTone }) {
  const isLast = (i: number) => i === props.of.length - 1;
  return (
    <View class="flex-row">
      <Each of={props.of} key="index">
        {(stop, i) => (
          <View class={`min-w-0 gap-2 ${isLast(i()) ? "w-40 shrink-0" : "flex-1"}`}>
            <View class="flex-row items-center">
              <View
                class={`size-8 shrink-0 items-center justify-center rounded-full border-[1.5px] ${TINT} ${STOP[props.tone].frame}`}
              >
                <Icon name={stop().icon} class={STOP[props.tone].icon} />
              </View>
              <If when={!isLast(i())}>
                <View class={`mx-1.5 h-0.5 flex-1 rounded-full ${TINT} ${LINE[props.tone]}`} />
              </If>
            </View>
            <View class={isLast(i()) ? "" : "pe-4"}>
              <If when={stop().onPress} else={<Words of={stop()} />}>
                {(press) => (
                  <Tile
                    testID={stop().testID}
                    accessibilityLabel={stop().accessibilityLabel ?? stop().name}
                    onPress={() => press()()}
                  >
                    <Words of={stop()} />
                  </Tile>
                )}
              </If>
            </View>
          </View>
        )}
      </Each>
    </View>
  );
}

function Words(props: { of: Stop }) {
  return (
    <View>
      <Label kind="note">{props.of.kind}</Label>
      {/* A flag is higher than the letters of many fonts, and would push its line down beside the others. */}
      <Clipped kind="title" class="h-6 leading-6" text={props.of.name} />
      {/* It keeps its place, so that the cards below stay where they are. */}
      <Clipped kind="note" class="min-h-4 tabular-nums" text={props.of.detail ?? ""} />
    </View>
  );
}
