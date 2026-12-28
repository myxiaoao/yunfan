// The way traffic takes, from this Mac to where it comes out, one stop after the other.
import { signal, View, type ViewRef } from "nsh";
import { Tile } from "./button";
import { Clipped } from "./clipped";
import { Icon, type IconName } from "./icon";
import { Label } from "./label";
import { drift, TINT } from "./motion";
import { inSight } from "./sight";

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

/** `light` is what goes along the line where traffic does. */
const LINE: Record<RouteTone, { bed: string; light?: string }> = {
  node: { bed: "bg-primary/25", light: "from-primary/0 via-primary to-primary/0" },
  direct: { bed: "bg-direct/25", light: "from-direct/0 via-direct to-direct/0" },
  warning: { bed: "bg-warning" },
  danger: { bed: "bg-destructive" },
  off: { bed: "bg-border" },
};
/** How long the light is, in points, and how long it takes from the first stop to the last. */
const LIGHT = 160;
const LIGHT_MS = 4500;
const STOP: Record<RouteTone, { frame: string; icon: string }> = {
  node: { frame: "border-primary bg-chosen", icon: "tint-primary" },
  direct: { frame: "border-direct bg-secondary", icon: "tint-foreground" },
  warning: { frame: "border-warning", icon: "tint-warning" },
  danger: { frame: "border-destructive", icon: "tint-destructive" },
  off: { frame: "border-border", icon: "tint-muted-foreground" },
};

/** One light goes all of the way, from stop to stop: it shows where to without a sign on each line. */
export function Route(props: { of: Stop[]; tone: RouteTone }) {
  const isLast = (i: number) => i === props.of.length - 1;
  const view = signal<ViewRef>();
  const isSeen = inSight(view);
  const gone = drift(
    () => !!LINE[props.tone].light && isSeen(),
    () => 1,
    LIGHT_MS,
  );
  /** From one stop to the next. */
  const step = signal(0);
  /** Where the light is on the line after the stop `i`, which shows only its own part of the way. */
  const at = (i: number) =>
    gone.interpolate({ inputRange: [-1, 0], outputRange: [(props.of.length - 1 - i) * step(), -LIGHT - i * step()] });
  return (
    <View ref={view} class="flex-row">
      <Each of={props.of} key="index">
        {(stop, i) => (
          <View class={`min-w-0 gap-2 ${isLast(i()) ? "w-40 shrink-0" : "flex-1"}`}>
            <View
              class="flex-row items-center"
              onLayout={(e) => i() === 0 && step.set(e.bounds.size.width)}
            >
              <View
                class={`size-8 shrink-0 items-center justify-center rounded-full border-[1.5px] ${TINT} ${STOP[props.tone].frame}`}
              >
                <Icon name={stop().icon} class={STOP[props.tone].icon} />
              </View>
              <If when={!isLast(i())}>
                <View
                  class={`mx-1.5 h-[3px] flex-1 overflow-hidden rounded-full ${TINT} ${LINE[props.tone].bed}`}
                >
                  <If when={LINE[props.tone].light}>
                    {(light) => (
                      <View
                        class={`absolute inset-y-0 start-0 bg-linear-to-r ${light()}`}
                        style={{ width: LIGHT, transform: [{ translateX: at(i()) }] }}
                      />
                    )}
                  </If>
                </View>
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
