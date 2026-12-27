// What a check of the network found, and what to do about it.
import { View } from "nsh";
import type { Quality } from "app-native";
import { linesOf } from "./groups";
import { t } from "./i18n";
import { mode } from "./kernel";
import { NOWHERE } from "./names";
import { addSubscription, openPage } from "./navigation";
import { checkNetwork, checking, checkProblem, checkShown, closeCheck, found, showSites, sitesShown } from "./network";
import { setSystemProxy } from "./settings";
import { SiteCheck } from "./SiteCheck";
import { visitAll, visiting } from "./sites";
import { isByRulesOnly, takesTraffic } from "./status";
import { subscriptions } from "./subscriptions";
import { Button } from "./ui/button";
import { Dialog } from "./ui/dialog";
import { Label, type LabelLook } from "./ui/label";
import { Problem } from "./ui/layout";

const VERDICTS: Record<string, { title: string; tone: LabelLook["tone"]; advice: string }> = {
  good: {
    get title() {
      return t("networkCheck.good");
    },
    tone: "success",
    get advice() {
      return t("networkCheck.goodDetail");
    },
  },
  offline: {
    get title() {
      return t("networkCheck.offline");
    },
    tone: "danger",
    get advice() {
      return t("networkCheck.offlineDetail");
    },
  },
  local: {
    get title() {
      return t("networkCheck.local");
    },
    tone: "warning",
    get advice() {
      return t("networkCheck.localDetail");
    },
  },
  node: {
    get title() {
      return t("networkCheck.node");
    },
    tone: "warning",
    get advice() {
      return t("networkCheck.nodeDetail");
    },
  },
  // A good network says nothing about traffic that takes another way than people think.
  direct: {
    get title() {
      return t("networkCheck.localGood");
    },
    tone: undefined,
    get advice() {
      return t("networkCheck.directDetail");
    },
  },
  unused: {
    get title() {
      return t("networkCheck.noNode");
    },
    tone: "warning",
    get advice() {
      return t("networkCheck.noNodeDetail");
    },
  },
  empty: {
    get title() {
      return t("networkCheck.noNodes");
    },
    tone: "warning",
    get advice() {
      return t("networkCheck.noNodesDetail");
    },
  },
  untaken: {
    get title() {
      return t("networkCheck.notCaptured");
    },
    tone: "warning",
    get advice() {
      return t("networkCheck.notCapturedDetail");
    },
  },
  refused: {
    get title() {
      return t("networkCheck.empty");
    },
    tone: "warning",
    get advice() {
      return t("networkCheck.emptyDetail");
    },
  },
  rules: {
    get title() {
      return t("networkCheck.localGood");
    },
    tone: undefined,
    get advice() {
      return t("networkCheck.byRules");
    },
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
  const again = () => {
    void checkNetwork();
    if (sitesShown()) void visitAll();
  };
  return (
    <Dialog open={checkShown()} accessibilityLabel={t("networkCheck.title")} onClose={closeCheck}>
      <View class="gap-1">
        <Label kind="title" tone={verdict()?.tone} live>
          {verdict()?.title ?? t("networkCheck.title")}
        </Label>
        <Label kind="detail" live>
          {verdict()?.advice ?? t("networkCheck.checking")}
        </Label>
      </View>
      <Problem text={checkProblem()} />
      <If when={found()}>
        {(result) => (
          <View class="gap-2">
            <Line name={t("networkCheck.localLine")} of={result().local} />
            <If when={result().node}>{(node) => <Line name={linesOf(result().name).title} of={node()} />}</If>
          </View>
        )}
      </If>
      <If when={sitesShown()}>
        <SiteCheck />
      </If>
      <View class="flex-row justify-end gap-2">
        <If when={!sitesShown() && !["offline", "local"].includes(kind())}>
          <Button testID="check-sites" label={t("networkCheck.sites")} disabled={!kind()} onPress={showSites} />
        </If>
        <If when={["node", "unused", "refused"].includes(kind())}>
          <Button testID="choose-node" label={t("networkCheck.chooseNode")} onPress={chooseNode} />
        </If>
        <If when={kind() === "empty"}>
          <Button testID="check-subscribe" label={t("networkCheck.addSubscription")} onPress={subscribe} />
        </If>
        <If when={kind() === "untaken"}>
          <Button testID="check-take" label={t("networkCheck.useProxy")} onPress={take} />
        </If>
        <Button
          testID="check-again"
          label={t("networkCheck.again")}
          busy={checking() || visiting().length > 0}
          onPress={again}
        />
        <Button testID="close-check" label={t("common.close")} onPress={closeCheck} />
      </View>
    </Dialog>
  );
}

function Line(props: { name: string; of: Quality }) {
  return (
    <View class="flex-row items-baseline gap-3">
      <Label class="flex-1 truncate">{props.name}</Label>
      <Label kind="note" class="tabular-nums">
        {t("networkCheck.quality", { jitter: props.of.jitter, lost: props.of.lost, asked: props.of.asked })}
      </Label>
      <Label class="w-20 text-end tabular-nums">
        {props.of.average == null ? t("networkCheck.noAnswer") : `${props.of.average} ms`}
      </Label>
    </View>
  );
}
