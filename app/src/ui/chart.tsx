// Lines over time.
import { View } from "nsh";
import { Area, Grid, Line, Plot } from "nsh/base/plot";

/** Two amounts over time, from the oldest at the start to now at the end. `length` is how many there are when
 * it is full, so the first ones begin at the end and not across all of it. */
export function RateChart(props: {
  accessibilityLabel: string;
  of: { up: number; down: number }[];
  length: number;
  /** The top of it. */
  most: number;
}) {
  const rows = () => {
    const missing = Array.from({ length: Math.max(0, props.length - props.of.length) }, () => null);
    return [...missing, ...props.of].map((rate) => ({ up: rate?.up ?? NaN, down: rate?.down ?? NaN }));
  };
  return (
    <Plot
      data={rows()}
      y="down"
      yScale={{ type: "linear", domain: [0, props.most] }}
      accessibilityLabel={props.accessibilityLabel}
      class="h-24"
    >
      <Grid y={[0, props.most / 2, props.most]} class="stroke-border" />
      <Area curve="linear" backgroundClass="bg-linear-to-b from-primary/30 via-primary/10 to-transparent" />
      <Line curve="linear" class="stroke-primary stroke-2" />
      <Line y="up" curve="linear" class="stroke-muted-foreground stroke-2" />
    </Plot>
  );
}

/** Which line is which. */
export const ChartKey = (props: { of: "down" | "up" }) => (
  <View class={`h-0.5 w-3 rounded-full ${props.of === "down" ? "bg-primary" : "bg-muted-foreground"}`} />
);
