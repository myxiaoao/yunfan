// Lines over time.
import { signal, View, type ViewRef } from "nsh";
import { Area, Line, Plot } from "nsh/base/plot";
import { Clipped, Hint } from "./clipped";
import { Label } from "./label";
import { t } from "../i18n";
import { Icon } from "./icon";
import { AHEAD, flow, rescale } from "./motion";
import { inSight } from "./sight";
import { drawn, heightOf, roomFor, wave } from "./wave";
import { WAY, type Way } from "./way";

/** The colors of what comes and what goes, wherever the two stand beside each other. */
const LOOK = {
  down: { key: "bg-primary", back: "fill-primary/20", front: "from-primary/40 to-primary/10", line: "stroke-primary" },
  up: { key: "bg-up", back: "fill-up/20", front: "from-up/40 to-up/10", line: "stroke-up" },
};

/** A speed over the last while as water along the end of a card, from the oldest at the start to now at the end, with
 * a new one each `every` milliseconds. `length` is how many there are when it is full. It has no words: it only shows
 * how lively it is. */
export function Spark(props: { way: "down" | "up"; of: number[]; length: number; every: number }) {
  const width = signal(0);
  const step = () => width() / (drawn(props.length) - AHEAD);
  const view = signal<ViewRef>();
  const isSeen = inSight(view);
  const x = flow(() => props.of, step, props.every, isSeen);
  const scaleY = rescale(() => heightOf(1, roomFor(props.of, props.length)));
  const look = () => LOOK[props.way];
  let last: ReturnType<typeof wave> = [];
  /** Drawn anew only for somebody to see. */
  const data = () => (isSeen() ? (last = wave(props.of, props.length)) : last);
  return (
    <View
      ref={view}
      class="min-h-20 flex-1 overflow-hidden rounded-b-2xl"
      onLayout={(e) => width.set(e.bounds.size.width)}
      style={{ pointerEvents: "none" }}
    >
      <Plot
        data={data()}
        y="front"
        yScale={{ type: "linear", domain: [0, 1.15] }}
        interactive={false}
        class="h-full origin-bottom"
        style={{ width: width() + AHEAD * step(), transform: [{ translateX: x }, { scaleY }] }}
      >
        <Area y1="back" curve="linear" class={look().back} />
        <Area curve="linear" backgroundClass={`bg-linear-to-b ${look().front}`} />
        <Line curve="linear" class={`stroke-2 ${look().line}`} />
      </Plot>
    </View>
  );
}

/** A part of a whole, in the color of where it went; `rest` is what nobody can tell of. */
export interface Part {
  way: Way | "rest";
  name: string;
  /** What the name leaves out. */
  detail?: string;
  /** Its amount in words. */
  text: string;
  amount: number;
}

const PART = { ...WAY, rest: "bg-amount/55" };

/** How a whole divides, with each part named below. `tight` leaves out the percents, which the bar says too. */
export function Split(props: { of: Part[]; tight?: boolean }) {
  const all = () => props.of.reduce((sum, p) => sum + p.amount, 0) || 1;
  const percent = (p: Part) => {
    const share = (p.amount / all()) * 100;
    return share > 0 && share < 1 ? "< 1%" : `${Math.round(share)}%`;
  };
  return (
    <View class="gap-3">
      <View class="h-2.5 flex-row gap-0.5 overflow-hidden rounded-full">
        <Each of={props.of.filter((p) => p.amount > 0)} key={(p: Part) => p.way}>
          {(part) => <View class={`min-w-1 ${PART[part().way]}`} style={{ flexGrow: part().amount, flexBasis: 0 }} />}
        </Each>
      </View>
      <View class="gap-1.5">
        <Each of={props.of} key={(p: Part) => p.way}>
          {(part) => (
            <View class="flex-row items-baseline gap-2">
              <View class={`size-2 shrink-0 self-center rounded-full ${PART[part().way]}`} />
              <Clipped kind="detail" class="min-w-0 flex-1" text={part().name} detail={part().detail} />
              <Label class="tabular-nums">{part().text}</Label>
              <If when={!props.tight}>
                <Label kind="note" class="w-10 text-end tabular-nums">
                  {percent(part())}
                </Label>
              </If>
            </View>
          )}
        </Each>
      </View>
    </View>
  );
}

/** What came and what went on each of some days, one over the other, the last day at the end. `name` is under some of
 * them only. `text` stands over a day, where there is room for that, and says more than the most of them alone. */
export function DayChart(props: {
  accessibilityLabel: string;
  of: { name: string; down: number; up: number; hint: string; text?: string }[];
  mostText?: string;
}) {
  const most = () => Math.max(1, ...props.of.map((d) => d.down + d.up));
  return (
    <View class="grow gap-1.5" accessibilityLabel={props.accessibilityLabel}>
      <If when={props.mostText}>
        {(text) => (
          <Label kind="note" class="tabular-nums">
            {text()}
          </Label>
        )}
      </If>
      <View class={`min-h-28 grow flex-row items-stretch gap-1 border-b border-border ${props.mostText ? "" : "pt-5"}`}>
        <Each of={props.of} key="index">
          {(day) => (
            <View class="flex-1 items-center justify-end" tooltip={<Hint text={day().hint} />}>
              <View
                class={`w-full max-w-10 items-center ${day().down + day().up ? "min-h-0.5" : ""}`}
                style={{ height: `${((day().down + day().up) / most()) * 100}%` }}
              >
                <Label kind="note" class="absolute -top-5 whitespace-nowrap tabular-nums">
                  {day().text ?? ""}
                </Label>
                <View class="w-full flex-1 overflow-hidden rounded-t-sm">
                  <Both down={day().down} up={day().up} upFirst />
                </View>
              </View>
            </View>
          )}
        </Each>
      </View>
      <View class="flex-row gap-1">
        <Each of={props.of} key="index">
          {(day) => (
            <View class="h-4 flex-1 items-center">
              <Label kind="note" class="absolute whitespace-nowrap tabular-nums">
                {day().name}
              </Label>
            </View>
          )}
        </Each>
      </View>
    </View>
  );
}

/** What came and what went, as the two parts of a bar with a gap between them. */
function Both(props: { down: number; up: number; upFirst?: boolean }) {
  const part = (way: "down" | "up") => (
    <If when={props[way] > 0}>
      <View class={LOOK[way].key} style={{ flexGrow: props[way], flexBasis: 0 }} />
    </If>
  );
  return (
    <View class={`flex-1 gap-0.5 ${props.upFirst ? "" : "flex-row"}`}>
      {part(props.upFirst ? "up" : "down")}
      {part(props.upFirst ? "down" : "up")}
    </View>
  );
}

/** A bar of a chart, `share` of its place long, that divides into what came and what went. */
export function Bar(props: { share: number; down: number; up: number }) {
  return (
    <View class="h-2 min-w-0.5 flex-row overflow-hidden rounded-e-sm" style={{ width: `${props.share * 100}%` }}>
      <Both down={props.down} up={props.up} />
    </View>
  );
}

/** Which color is which. */
export const ChartKeys = () => (
  <View class="flex-row items-center gap-4">
    <Each of={["down", "up"] as const}>
      {(way) => (
        <View class="flex-row items-center gap-1.5">
          <View class={`size-2 rounded-full ${LOOK[way()].key}`} />
          <Label kind="note">{way() === "down" ? t("trafficView.download") : t("trafficView.upload")}</Label>
        </View>
      )}
    </Each>
  </View>
);

/** The arrow of what comes or goes, in its color. */
export const WayIcon = (props: { of: "down" | "up"; size?: "sm" }) => (
  <Icon
    name={props.of === "down" ? "arrowDown" : "arrowUp"}
    size={props.size}
    class={props.of === "down" ? "tint-primary" : "tint-up"}
  />
);

/** How something did the last times, one beside the other: taller is slower, and red is no answer. */
export function Marks(props: {
  of: { size: number; tone: "success" | "muted" | "warning" | "danger" }[];
  hint: string;
}) {
  return (
    <View class="h-3 flex-row items-end gap-px" accessibilityLabel={props.hint} tooltip={<Hint text={props.hint} />}>
      <Each of={props.of} key="index">
        {(mark) => (
          <View
            class={`w-[3px] rounded-full ${MARK[mark().tone]}`}
            style={{ height: 3 + 9 * Math.min(1, mark().size) }}
          />
        )}
      </Each>
    </View>
  );
}
const MARK = {
  success: "bg-success",
  muted: "bg-muted-foreground",
  warning: "bg-warning",
  danger: "bg-destructive",
};
