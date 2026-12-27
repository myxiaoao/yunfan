// How fast what comes or goes is, and how much it was.
import { View } from "nsh";
import { isTight } from "./connection-view";
import { bytes, rate } from "./format";
import { t } from "./i18n";
import { isRunning, rateNow, REFRESH_MS } from "./kernel";
import { rates, RATE_SECONDS } from "./rates";
import { Spark, WayIcon } from "./ui/chart";
import { Hint } from "./ui/clipped";
import { Figure, Label } from "./ui/label";
import { Card } from "./ui/surface";

/** `moved` is how much it was in all of `span`, which counts as much as the speed where a card is `wide`. */
export function SpeedCard(props: { of: "down" | "up"; span: string; moved: number; wide?: boolean }) {
  /** What came before a stop says nothing of now. */
  const shown = () => (isRunning() ? rates().map((r) => r[props.of]) : []);
  const peak = () => Math.max(0, ...shown());
  const now = () => rateNow(shown().at(-1) ?? 0);
  const Peak = () => (
    <View tooltip={<Hint text={t("overview.lastMinute")} />}>
      <Label kind="note" class="min-h-4 tabular-nums">
        {peak() ? t("overview.peak", { rate: rate(peak()) }) : ""}
      </Label>
    </View>
  );
  return (
    <Card class="min-w-0 flex-1">
      <View class="gap-2 p-4 pb-0">
        <View class="h-6 flex-row items-center gap-2">
          <WayIcon of={props.of} />
          <Label kind="detail" class="min-w-0 flex-1 truncate">
            {props.of === "down" ? t("trafficView.download") : t("trafficView.upload")}
          </Label>
          <If when={!props.wide && !isTight()}>
            <Peak />
          </If>
        </View>
        <If
          when={props.wide}
          else={
            <>
              <Figure text={now()} />
              <Label kind="note" class="tabular-nums">
                {`${props.span} ${bytes(props.moved)}`}
              </Label>
            </>
          }
        >
          <View class="flex-row">
            <View class="flex-1 gap-2">
              <Figure text={now()} />
              <Peak />
            </View>
            <View class="flex-1 gap-2">
              <Figure text={bytes(props.moved)} />
              <Label kind="note">{props.span}</Label>
            </View>
          </View>
        </If>
      </View>
      <Spark way={props.of} of={shown()} length={RATE_SECONDS} every={REFRESH_MS} />
    </Card>
  );
}
