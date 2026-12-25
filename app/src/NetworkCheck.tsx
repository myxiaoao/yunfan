// What a check of the network found, and what to do about it.
import { View } from "nsh";
import type { Quality } from "app-native";
import { linesOf } from "./groups";
import { mode } from "./kernel";
import { NOWHERE } from "./names";
import { addSubscription, openPage } from "./navigation";
import { checkNetwork, checking, checkProblem, checkShown, closeCheck, found } from "./network";
import { setSystemProxy } from "./settings";
import { isByRulesOnly, takesTraffic } from "./status";
import { subscriptions } from "./subscriptions";
import { Button } from "./ui/button";
import { Dialog } from "./ui/dialog";
import { Label, type LabelLook } from "./ui/label";
import { Problem } from "./ui/layout";

const VERDICTS: Record<string, { title: string; tone: LabelLook["tone"]; advice: string }> = {
  good: {
    title: "网络正常",
    tone: "success",
    advice: "本地网络和节点都正常。如果只有个别网站打不开，可以在规则页查询它的走向。",
  },
  offline: { title: "连不上网络", tone: "danger", advice: "先检查 Wi-Fi 或网线，再看路由器。" },
  local: {
    title: "本地网络不稳定",
    tone: "warning",
    advice: "问题出在到达节点之前，换节点没有用。可以靠近路由器，或换一个网络再试。",
  },
  node: { title: "节点不稳定", tone: "warning", advice: "本地网络正常，问题在节点。可以换一个节点。" },
  // A good network says nothing about traffic that takes another way than people think.
  direct: { title: "本地网络正常", tone: undefined, advice: "现在是“全部直连”，流量不经过节点。" },
  unused: { title: "没有使用节点", tone: "warning", advice: "本地网络正常，但流量正在直接出去。先选择一个节点。" },
  empty: { title: "还没有节点", tone: "warning", advice: "本地网络正常。添加订阅或节点后才能走代理。" },
  untaken: {
    title: "没有接管流量",
    tone: "warning",
    advice: "本地网络正常，但系统代理和 TUN 模式都没有生效，多数软件不会经过云帆。",
  },
  refused: {
    title: "没有可用的节点",
    tone: "warning",
    advice: "本地网络正常，但正在用的策略组里没有节点，连接会被拒绝。换一条线路，或检查这个策略组怎样挑选节点。",
  },
  rules: {
    title: "本地网络正常",
    tone: undefined,
    advice: "没有命中规则的流量直接出去，只有规则指定的流量经过节点。可以在规则页查询一个网站的走向。",
  },
};

/** What the kernel found, and what it cannot know: whether anything goes through the node at all. */
function verdictOf(now: NonNullable<ReturnType<typeof found>>): string {
  if (now.verdict !== "good") return now.verdict;
  if (mode() === "direct") return "direct";
  if (!subscriptions().length) return "empty";
  if (now.name === NOWHERE) return "refused";
  if (!now.node && !isByRulesOnly()) return "unused";
  if (!takesTraffic()) return "untaken";
  return now.node ? "good" : "rules";
}

export function NetworkCheck() {
  const kind = () => {
    const now = found();
    return now ? verdictOf(now) : "";
  };
  const verdict = () => VERDICTS[kind()];
  const chooseNode = () => {
    closeCheck();
    openPage("nodes");
  };
  const take = () => {
    closeCheck();
    void setSystemProxy(true);
  };
  const subscribe = () => {
    closeCheck();
    addSubscription();
  };
  return (
    <Dialog open={checkShown()} accessibilityLabel="检查网络" onClose={closeCheck}>
      <View class="gap-1">
        <Label kind="title" tone={verdict()?.tone} live>
          {verdict()?.title ?? "检查网络"}
        </Label>
        <Label kind="detail" live>
          {verdict()?.advice ?? "分别测试本地网络和当前节点，大约需要几秒。"}
        </Label>
      </View>
      <Problem text={checkProblem()} />
      <If when={found()}>
        {(result) => (
          <View class="gap-2">
            <Line name="本地网络" of={result().local} />
            <If when={result().node}>{(node) => <Line name={linesOf(result().name).title} of={node()} />}</If>
          </View>
        )}
      </If>
      <View class="flex-row justify-end gap-2">
        <If when={["node", "unused", "refused"].includes(kind())}>
          <Button testID="choose-node" label="选择节点" onPress={chooseNode} />
        </If>
        <If when={kind() === "empty"}>
          <Button testID="check-subscribe" label="添加订阅…" onPress={subscribe} />
        </If>
        <If when={kind() === "untaken"}>
          <Button testID="check-take" label="打开系统代理" onPress={take} />
        </If>
        <Button testID="check-again" label="重新检查" busy={checking()} onPress={checkNetwork} />
        <Button testID="close-check" label="关闭" onPress={closeCheck} />
      </View>
    </Dialog>
  );
}

function Line(props: { name: string; of: Quality }) {
  return (
    <View class="flex-row items-center gap-3">
      <Label class="flex-1 truncate">{props.name}</Label>
      <Label kind="note" class="tabular-nums">
        {`波动 ${props.of.jitter} ms · 丢失 ${props.of.lost}/${props.of.asked}`}
      </Label>
      <Label class="w-20 text-end tabular-nums">
        {props.of.average == null ? "没有响应" : `${props.of.average} ms`}
      </Label>
    </View>
  );
}
