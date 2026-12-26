// Lines over time.
import { signal, View } from "nsh";
import { Area, Line, Plot } from "nsh/base/plot";
import { Hint } from "./clipped";
import { flow } from "./motion";

/** Points drawn from one amount to the next, for a line without corners. */
const FINE = 6;

/** From one amount to the next as a wave, which never goes past either: no speed is below nothing. */
function smooth(all: (number | null)[]): number[] {
  const fine = all.slice(1).flatMap((to, i) => {
    const from = all[i] ?? 0;
    return Array.from({ length: FINE }, (_, k) => {
      const share = k / FINE;
      return to == null ? NaN : from + (to - from) * share * share * (3 - 2 * share);
    });
  });
  return [...fine, all.at(-1) ?? NaN];
}

/** Two amounts over time, from the oldest at the start to now at the end, with a new one each `every`
 * milliseconds. `length` is how many there are when it is full, so the first ones begin at the end and not
 * across all of it. */
export function RateChart(props: {
  accessibilityLabel: string;
  of: { up: number; down: number }[];
  length: number;
  every: number;
  /** The top of it. */
  most: number;
}) {
  const width = signal(0);
  // One is always outside: the oldest that leaves, or the newest that comes.
  const step = () => width() / (props.length - 2);
  const x = flow(() => props.of, step, props.every);
  const rows = () => {
    const missing = Array.from({ length: Math.max(0, props.length - props.of.length) }, () => null);
    const down = smooth([...missing, ...props.of.map((rate) => rate.down)]);
    const up = smooth([...missing, ...props.of.map((rate) => rate.up)]);
    return down.map((amount, i) => ({ down: amount, up: up[i]! }));
  };
  return (
    <View class="h-24 overflow-hidden" onLayout={(e) => width.set(e.bounds.size.width)}>
      <View class="absolute inset-0 justify-between">
        <Each of={[0, 1, 2]}>{() => <View class="h-px bg-border" />}</Each>
      </View>
      <Plot
        data={rows()}
        y="down"
        yScale={{ type: "linear", domain: [0, props.most] }}
        accessibilityLabel={props.accessibilityLabel}
        interactive={false}
        class="h-full"
        style={{ width: width() + step(), transform: [{ translateX: x }] }}
      >
        <Area curve="linear" backgroundClass="bg-linear-to-b from-primary/30 via-primary/10 to-transparent" />
        <Line y="up" curve="linear" class="stroke-muted-foreground stroke-[1.5]" />
        <Line curve="linear" class="stroke-primary stroke-2" />
      </Plot>
    </View>
  );
}

/** Which line is which. */
export const ChartKey = (props: { of: "down" | "up" }) => (
  <View class={`h-0.5 w-3 rounded-full ${props.of === "down" ? "bg-primary" : "bg-muted-foreground"}`} />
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
