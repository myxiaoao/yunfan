// How much went through the kernel in the last days, by node, by program and by day.
import { cleanup, resource, signal, Text, View } from "nsh";
import { Tooltip } from "nsh/base";
import { Traffic, type Share } from "app-native";
import { bytes } from "./format";
import { targetName } from "./rules";
import { Button } from "./ui/button";
import { Choices } from "./ui/choice";
import { confirm } from "./ui/dialog";
import { Empty, Heading, Page } from "./ui/layout";

const REFRESH_MS = 5000;
/** The names shown one by one; the others are one line. */
const NAMED = 10;
const RANGES = [
  { value: 1, label: "今天", testID: "traffic-1" },
  { value: 7, label: "最近 7 天", testID: "traffic-7" },
  { value: 30, label: "最近 30 天", testID: "traffic-30" },
];
const range = signal(1);

const sum = (s: Share) => s.upload + s.download;

export function TrafficView() {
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
  return (
    <Page>
      <View class="flex-row items-center gap-3">
        <Choices
          accessibilityLabel="统计的时间"
          of={RANGES}
          value={range()}
          onChange={({ value }) => range.set(value)}
        />
        <Text class="flex-1 text-sm text-muted-foreground tabular-nums">
          {`下载 ${bytes(total().download)} · 上传 ${bytes(total().upload)}`}
        </Text>
        <Button testID="clear-traffic" label="清空…" onPress={clear} />
      </View>
      <If when={total().download + total().upload > 0} else={<Empty text="这段时间还没有流量，统计在云帆运行时进行" />}>
        <If when={range() > 1}>
          <Bars title="按日期" of={[...(summary()?.days ?? [])].reverse()} name={(s) => s.name} />
        </If>
        <Bars title="按节点" of={folded(summary()?.nodes ?? [])} name={(s) => targetName(s.name) || "未知"} />
        <Bars title="按软件" of={folded(summary()?.programs ?? [])} name={(s) => s.name || "未知"} />
        <Text class="text-xs text-muted-foreground">
          不到一秒的连接只计入总量，不计入节点和软件。数据保留 90 天，只存在这台电脑上
        </Text>
      </If>
    </Page>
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
      <Heading title={props.title} />
      <Each of={props.of} key={(s: Share) => s.name}>
        {(share) => (
          <View
            class="flex-row items-center gap-3 rounded-md py-1 hover:bg-muted"
            accessibilityLabel={`${props.name(share())} ${bytes(sum(share()))}`}
            tooltip={
              <Tooltip class="rounded-md border border-border bg-popover px-2 py-1 shadow-md">
                <Text class="text-xs text-popover-foreground">
                  {`下载 ${bytes(share().download)} · 上传 ${bytes(share().upload)}`}
                </Text>
              </Tooltip>
            }
          >
            <Text class="w-56 truncate text-sm text-foreground">{props.name(share())}</Text>
            <View class="flex-1">
              <View
                class="h-2 min-w-0.5 rounded-r-sm bg-muted-foreground"
                style={{ width: `${(sum(share()) / most()) * 100}%` }}
              />
            </View>
            <Text class="w-20 text-right text-sm text-foreground tabular-nums">{bytes(sum(share()))}</Text>
          </View>
        )}
      </Each>
    </View>
  );
}
