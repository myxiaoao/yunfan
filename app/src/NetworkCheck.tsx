// What a check of the network found, and what to do about it.
import { View } from "nsh";
import type { Quality } from "app-native";
import { linesOf } from "./groups";
import { openPage } from "./navigation";
import { checkNetwork, checking, checkProblem, checkShown, closeCheck, found } from "./network";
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
};

export function NetworkCheck() {
  const verdict = () => VERDICTS[found()?.verdict ?? ""];
  const chooseNode = () => {
    closeCheck();
    openPage("nodes");
  };
  return (
    <Dialog open={checkShown()} accessibilityLabel="检查网络" onClose={closeCheck}>
      <View class="gap-1">
        <Label kind="title" tone={verdict()?.tone}>
          {verdict()?.title ?? "检查网络"}
        </Label>
        <Label kind="detail">{verdict()?.advice ?? "分别测试本地网络和当前节点，大约需要几秒。"}</Label>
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
        <If when={found()?.verdict === "node"}>
          <Button testID="choose-node" label="选择节点" onPress={chooseNode} />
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
