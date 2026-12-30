// How much went through the kernel in the last days, by node, by program and by day.
import { resource, signal, View, type JSX } from "nsh";
import { Traffic, type Share } from "app-native";
import { sendTo, whereTo } from "./ConnectionDetails";
import { sitesOf } from "./domains";
import { bytes, date } from "./format";
import { splitTag } from "./groups";
import { t } from "./i18n";
import { PageBar } from "./PageBar";
import { isWithoutNode } from "./names";
import { targetName } from "./rules";
import { keepLooking } from "./seen";
import { SpeedCard } from "./SpeedCard";
import type { MenuItem } from "nsh/desktop";
import { Button } from "./ui/button";
import { Bar, ChartKeys, DayChart, WayIcon } from "./ui/chart";
import { Hint } from "./ui/clipped";
import { confirm } from "./ui/dialog";
import { Baseline, Label } from "./ui/label";
import { Beside, Empty, Page } from "./ui/layout";
import { MenuTile } from "./ui/menu";
import { Select } from "./ui/select";
import { Card } from "./ui/surface";
import { WayMark, type Way } from "./ui/way";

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

export const sum = (s: { upload: number; download: number }) => s.upload + s.download;
export const mostOf = (days: { down: number; up: number }[]) => Math.max(0, ...days.map((d) => d.down + d.up));

/** `tabs` are those of the page it is a view of. */
export function TrafficView(props: { tabs: JSX.Element }) {
  const summary = resource(range, (days) => Traffic.summary(days));
  const hosts = resource(() => Traffic.hosts());
  keepLooking(() => {
    summary.refetch();
    hosts.refetch();
  }, REFRESH_MS);
  const sites = () => sitesOf(hosts() ?? []).slice(0, NAMED);
  const clear = async () => {
    const goOn = await confirm({
      title: t("trafficView.askClear"),
      description: t("trafficView.askClearDetail"),
      action: t("trafficView.clear"),
    });
    if (!goOn) return;
    await Traffic.clear();
    summary.refetch();
    hosts.refetch();
  };
  const total = () => ({ upload: summary()?.upload ?? 0, download: summary()?.download ?? 0 });
  const span = () => RANGES.find((r) => r.value === range())?.label ?? "";
  const days = () => daysOf(summary()?.days ?? [], range());
  const hasAny = () => total().download + total().upload > 0;
  return (
    <View class="flex-1">
      <PageBar title={t("page.connections")} below={props.tabs}>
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
        <Beside>
          <SpeedCard wide of="down" span={span()} moved={total().download} />
          <SpeedCard wide of="up" span={span()} moved={total().upload} />
        </Beside>
        <If when={summary() && !hasAny()}>
          <Empty text={t("trafficView.none")} />
        </If>
        <If when={hasAny()}>
          <If when={range() > 1}>
            <Card class="gap-2 p-4">
              <View class="flex-row items-center justify-between">
                <Label kind="heading">{t("trafficView.byDay")}</Label>
                <ChartKeys />
              </View>
              <DayChart accessibilityLabel={t("trafficView.byDay")} of={days()} mostText={bytes(mostOf(days()))} />
            </Card>
          </If>
          <Beside>
            <View class="min-w-0 flex-1 gap-3">
              <Card class="p-4">
                <Bars
                  title={t("trafficView.byNode")}
                  of={folded(summary()?.nodes ?? [])}
                  name={nameOfNode}
                  way={wayOfNode}
                  empty={t("overview.tooShort")}
                />
              </Card>
              {/* Those of the days before are kept nowhere. */}
              <If when={range() === 1}>
                <Card class="p-4">
                  <Bars
                    title={t("trafficView.bySite")}
                    about={t("trafficView.untilQuit")}
                    of={sites()}
                    name={(s) => s.name}
                    way={(s) => wayOfNode({ ...s, name: s.node })}
                    menu={(s) => sendTo(whereTo(s.name))}
                    empty={t("trafficView.noSites")}
                  />
                </Card>
              </If>
            </View>
            <View class="min-w-0 flex-1">
              <Card class="p-4">
                <Bars
                  title={t("trafficView.byProgram")}
                  of={folded(summary()?.programs ?? [])}
                  name={nameOfProgram}
                  empty={t("overview.tooShort")}
                />
              </Card>
            </View>
          </Beside>
          <Label kind="note">{t("trafficView.detail")}</Label>
        </If>
      </Page>
    </View>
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

/** The node before its subscription, which is what a short line cuts off. */
export function nameOfNode(s: Share): string {
  const { title, source } = splitTag(s.name);
  // One with a subscription is a node, whatever it is called.
  return (source ? `${title} · ${source}` : targetName(title)) || t("trafficView.unknown");
}
export const nameOfProgram = (s: Share) => s.name || t("trafficView.unknown");

/** By its own name, as the groups may be others by now. */
export function wayOfNode(s: Share): Way {
  if (isWithoutNode(s.name)) return "direct";
  return s.name === "REJECT" ? "blocked" : "node";
}

/** A line for each, as long as its traffic beside the most. `way` marks where it went, and `menu` is what a press
 * offers to do about it. */
export function Bars<T extends Share>(props: {
  title?: string;
  /** Beside the title. */
  about?: string;
  of: T[];
  name: (share: T) => string;
  way?: (share: T) => Way;
  menu?: (share: T) => MenuItem[];
  /** What it says without any. */
  empty?: string;
}) {
  const most = () => Math.max(1, ...props.of.map(sum));
  /** The name too, which may be cut. */
  const hint = (share: T) =>
    `${props.name(share)}\n${t("trafficView.moved", { down: bytes(share.download), up: bytes(share.upload) })}`;
  const line = (share: () => T) => (
    <View
      class="gap-1 py-0.5"
      accessibilityLabel={`${props.name(share())} ${bytes(sum(share()))}`}
      tooltip={<Hint text={hint(share())} />}
    >
      <View class="flex-row items-center gap-3">
        <View class="min-w-0 flex-1 flex-row items-center gap-2">
          <If when={props.way?.(share())}>{(way) => <WayMark of={way()} />}</If>
          <Label class="min-w-0 flex-1 truncate">{props.name(share())}</Label>
        </View>
        <Moved of="down" amount={share().download} />
        <Moved of="up" amount={share().upload} />
      </View>
      <Bar share={sum(share()) / most()} down={share().download} up={share().upload} />
    </View>
  );
  return (
    <View class="gap-2">
      <If when={props.title}>
        {(title) => (
          <Baseline class="gap-2">
            <Label kind="heading">{title()}</Label>
            <Label kind="note">{props.about ?? ""}</Label>
          </Baseline>
        )}
      </If>
      <If when={props.of.length} else={<Label kind="detail">{props.empty ?? ""}</Label>}>
        <Each of={props.of} key={(s: T) => s.name}>
          {(share) => (
            <If when={props.menu} else={line(share)}>
              {(menu) => (
                <MenuTile
                  testID={`share-${share().name}`}
                  accessibilityLabel={t("trafficView.route", { name: props.name(share()) })}
                  items={menu()(share())}
                >
                  {line(share)}
                </MenuTile>
              )}
            </If>
          )}
        </Each>
      </If>
    </View>
  );
}

const Moved = (props: { of: "down" | "up"; amount: number }) => (
  <View class="w-18 flex-row items-center justify-end gap-1">
    <WayIcon of={props.of} size="sm" />
    <Label kind="note" class="tabular-nums">
      {bytes(props.amount)}
    </Label>
  </View>
);

/** The days up to today, also those without traffic, which are not among the ones counted. `isShort` names them
 * by the day of the month alone. */
export function daysOf(counted: Share[], length: number, isShort = false) {
  const byName = new Map(counted.map((s) => [s.name, s]));
  // Few enough names to stand beside each other, and always that of today.
  const apart = length > 7 ? 5 : 1;
  return Array.from({ length }, (_, i) => {
    const back = length - 1 - i;
    const at = new Date();
    at.setDate(at.getDate() - back);
    const name = date(at.getTime());
    const share = byName.get(name) ?? { name, upload: 0, download: 0 };
    const moved = t("trafficView.moved", { down: bytes(share.download), up: bytes(share.upload) });
    return {
      name: back % apart ? "" : name.slice(isShort ? 8 : 5),
      down: share.download,
      up: share.upload,
      hint: `${name}  ${moved}`,
    };
  });
}
