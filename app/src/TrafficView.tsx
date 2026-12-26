// How much went through the kernel in the last days, by node, by program and by day.
import { cleanup, resource, signal, View, type JSX } from "nsh";
import { Traffic, type Share } from "app-native";
import { bytes, rate } from "./format";
import { t } from "./i18n";
import { PageBar } from "./PageBar";
import { REFRESH_MS as POLL_MS } from "./kernel";
import { rates, RATE_SECONDS } from "./rates";
import { targetName } from "./rules";
import { Button } from "./ui/button";
import { ChartKey, RateChart } from "./ui/chart";
import { Hint } from "./ui/clipped";
import { confirm } from "./ui/dialog";
import { Label } from "./ui/label";
import { Empty, Page } from "./ui/layout";
import { Select } from "./ui/select";
import { Bar, Card } from "./ui/surface";

const REFRESH_MS = 5000;
/** The names shown one by one; the others are one line. */
const NAMED = 10;
const RANGES = [
  {
    value: 1,
    get label() {
      return t("trafficView.today");
    },
  },
  {
    value: 7,
    get label() {
      return t("trafficView.week");
    },
  },
  {
    value: 30,
    get label() {
      return t("trafficView.month");
    },
  },
];
const range = signal(1);

const sum = (s: Share) => s.upload + s.download;

/** `tabs` are those of the page it is a view of. */
export function TrafficView(props: { tabs: JSX.Element }) {
  const summary = resource(range, (days) => Traffic.summary(days));
  const timer = setInterval(() => summary.refetch(), REFRESH_MS);
  cleanup(() => clearInterval(timer));
  const clear = async () => {
    const goOn = await confirm({
      title: t("trafficView.askClear"),
      description: t("trafficView.askClearDetail"),
      action: t("trafficView.clear"),
    });
    if (!goOn) return;
    await Traffic.clear();
    summary.refetch();
  };
  const total = () => ({ upload: summary()?.upload ?? 0, download: summary()?.download ?? 0 });
  const hasAny = () => total().download + total().upload > 0;
  return (
    <View class="flex-1">
      <PageBar>
        {props.tabs}
        <View class="flex-1" />
        <Select
          testID="traffic-range"
          accessibilityLabel={t("trafficView.span")}
          of={RANGES}
          value={range()}
          onChange={({ value }) => range.set(value)}
        />
        <Button testID="clear-traffic" label={t("trafficView.clearAll")} onPress={clear} />
      </PageBar>
      <Page>
        <LastMinute />
        <If when={summary() && !hasAny()}>
          <Empty text={t("trafficView.none")} />
        </If>
        <If when={hasAny()}>
          <View class="flex-row gap-3">
            <Total title={t("trafficView.download")} of={total().download} />
            <Total title={t("trafficView.upload")} of={total().upload} />
          </View>
          <If when={range() > 1}>
            <Bars title={t("trafficView.byDay")} of={[...(summary()?.days ?? [])].reverse()} name={(s) => s.name} />
          </If>
          <Bars
            title={t("trafficView.byNode")}
            of={folded(summary()?.nodes ?? [])}
            name={(s) => targetName(s.name) || t("trafficView.unknown")}
          />
          <Bars
            title={t("trafficView.byProgram")}
            of={folded(summary()?.programs ?? [])}
            name={(s) => s.name || t("trafficView.unknown")}
          />
          <Label kind="note">{t("trafficView.detail")}</Label>
        </If>
      </Page>
    </View>
  );
}

/** The speed of the last minute, which shows a stop that the number of now does not. */
function LastMinute() {
  const peak = (key: "up" | "down") => Math.max(0, ...rates().map((r) => r[key]));
  const now = () => rates().at(-1) ?? { up: 0, down: 0 };
  const figures = [
    { key: "down", name: () => t("trafficView.download") },
    { key: "up", name: () => t("trafficView.upload") },
  ] as const;
  return (
    <Card class="gap-2 p-3">
      <View class="flex-row items-center gap-4">
        <Label kind="note" class="flex-1">
          {t("trafficView.lastMinute")}
        </Label>
        <Each of={figures}>
          {(figure) => (
            <View class="flex-row items-center gap-1.5">
              <ChartKey of={figure().key} />
              <Label kind="note" class="tabular-nums">
                {t("trafficView.speed", {
                  name: figure().name(),
                  now: rate(now()[figure().key]),
                  peak: rate(peak(figure().key)),
                })}
              </Label>
            </View>
          )}
        </Each>
      </View>
      <RateChart
        accessibilityLabel={t("trafficView.lastMinute")}
        of={rates()}
        length={RATE_SECONDS}
        every={POLL_MS}
        most={roomFor(Math.max(peak("up"), peak("down")))}
      />
    </Card>
  );
}

/** A top that holds still while the speed changes a little: 1, 2, 4 and so on, from 16 KB on. */
function roomFor(most: number): number {
  let top = 16 * 1024;
  while (top < most) top *= 2;
  return top;
}

function Total(props: { title: string; of: number }) {
  return (
    <Card class="flex-1 gap-1 p-3">
      <Label kind="note">{props.title}</Label>
      <Label kind="figure">{bytes(props.of)}</Label>
    </Card>
  );
}

/** The first ones, and one for all others. */
function folded(shares: Share[]): Share[] {
  const others = shares.slice(NAMED);
  if (others.length < 2) return shares;
  const total = (key: "upload" | "download") => others.reduce((all, s) => all + s[key], 0);
  return [
    ...shares.slice(0, NAMED),
    { name: t("trafficView.others", { count: others.length }), upload: total("upload"), download: total("download") },
  ];
}

/** A line for each, as long as its traffic beside the most. */
function Bars(props: { title: string; of: Share[]; name: (share: Share) => string }) {
  const most = () => Math.max(1, ...props.of.map(sum));
  return (
    <Card class="gap-1 p-3">
      <Label kind="heading">{props.title}</Label>
      <Each of={props.of} key={(s: Share) => s.name}>
        {(share) => (
          <View
            class="flex-row items-center gap-3 py-1"
            accessibilityLabel={`${props.name(share())} ${bytes(sum(share()))}`}
            tooltip={
              <Hint text={t("trafficView.moved", { down: bytes(share().download), up: bytes(share().upload) })} />
            }
          >
            <Label class="w-56 truncate">{props.name(share())}</Label>
            <Bar share={sum(share()) / most()} />
            <Label class="w-20 text-end tabular-nums">{bytes(sum(share()))}</Label>
          </View>
        )}
      </Each>
    </Card>
  );
}
