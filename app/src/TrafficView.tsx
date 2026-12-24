// How much went through the kernel in the last days, by node, by program and by day.
import { cleanup, resource, signal, View, type JSX } from "nsh";
import { Traffic, type Share } from "app-native";
import { bytes } from "./format";
import { PageBar } from "./PageBar";
import { targetName } from "./rules";
import { Button } from "./ui/button";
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
  { value: 1, label: "今天" },
  { value: 7, label: "最近 7 天" },
  { value: 30, label: "最近 30 天" },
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
      title: "清空流量统计？",
      description: "全部日期的统计都会删除，不能恢复。",
      action: "清空",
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
          accessibilityLabel="统计的时间"
          of={RANGES}
          value={range()}
          onChange={({ value }) => range.set(value)}
        />
        <Button testID="clear-traffic" label="清空…" onPress={clear} />
      </PageBar>
      <Page>
        <If when={summary() && !hasAny()}>
          <Empty text="这段时间还没有流量，统计在云帆运行时进行。" />
        </If>
        <If when={hasAny()}>
          <View class="flex-row gap-3">
            <Total title="下载" of={total().download} />
            <Total title="上传" of={total().upload} />
          </View>
          <If when={range() > 1}>
            <Bars title="按日期" of={[...(summary()?.days ?? [])].reverse()} name={(s) => s.name} />
          </If>
          <Bars title="按节点" of={folded(summary()?.nodes ?? [])} name={(s) => targetName(s.name) || "未知"} />
          <Bars title="按软件" of={folded(summary()?.programs ?? [])} name={(s) => s.name || "未知"} />
          <Label kind="note">不到一秒的连接只计入总量，不计入节点和软件。数据保留 90 天，只存在这台电脑上。</Label>
        </If>
      </Page>
    </View>
  );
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
    { name: `其他 ${others.length} 个`, upload: total("upload"), download: total("download") },
  ];
}

/** A line for each, as long as its traffic beside the most. */
function Bars(props: { title: string; of: Share[]; name: (share: Share) => string }) {
  const most = () => Math.max(1, ...props.of.map(sum));
  return (
    <View class="gap-1">
      <Label kind="heading" class="pt-2">
        {props.title}
      </Label>
      <Each of={props.of} key={(s: Share) => s.name}>
        {(share) => (
          <View
            class="flex-row items-center gap-3 py-1"
            accessibilityLabel={`${props.name(share())} ${bytes(sum(share()))}`}
            tooltip={<Hint text={`下载 ${bytes(share().download)} · 上传 ${bytes(share().upload)}`} />}
          >
            <Label class="w-56 truncate">{props.name(share())}</Label>
            <Bar share={sum(share()) / most()} />
            <Label class="w-20 text-end tabular-nums">{bytes(sum(share()))}</Label>
          </View>
        )}
      </Each>
    </View>
  );
}
