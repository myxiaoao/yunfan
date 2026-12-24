// A policy group while it changes: its name, how it chooses, and what it chooses from.
import { resource, Text, View } from "nsh";
import { Policies } from "app-native";
import { message } from "./kernel";
import {
  candidates,
  changeDraft,
  closeDraft,
  draft,
  leaveDraft,
  patternOf,
  policyProblem,
  REGIONS,
  savePolicy,
  savingPolicy,
  type Draft,
} from "./policies";
import { targetName } from "./rules";
import { subscriptions } from "./subscriptions";
import { Button, Option } from "./ui/button";
import { Choices, Switch } from "./ui/choice";
import { Field, TextField } from "./ui/field";
import { onEscape } from "./ui/keys";
import { Problem } from "./ui/layout";

const WAYS = [
  { value: false, label: "手动选择", testID: "policy-by-hand" },
  { value: true, label: "自动选最快", testID: "policy-automatic" },
];
/** The nodes a preview names. */
const NAMED = 5;

const flip = (list: string[], item: string) => (list.includes(item) ? list.filter((i) => i !== item) : [...list, item]);

export function PolicyEditor() {
  return <If when={draft()}>{(now) => <Editor of={now()} />}</If>;
}

function Editor(props: { of: Draft }) {
  onEscape(() => void leaveDraft());
  return (
    <View class="gap-4 rounded-lg border border-border bg-muted/40 p-3">
      <View class="flex-row items-center gap-2">
        <TextField
          testID="policy-name"
          class="flex-1"
          accessibilityLabel="策略组名称"
          placeholder="策略组名称，例如 香港"
          autoFocus
          value={props.of.name}
          onChange={({ value }) => changeDraft({ name: value })}
          onSubmit={savePolicy}
        />
        <Choices
          accessibilityLabel="选择方式"
          of={WAYS}
          value={props.of.automatic}
          onChange={({ value }) => changeDraft({ automatic: value })}
        />
      </View>
      <Chips
        id="include"
        title="包含的策略组"
        detail="按选择的顺序排列，第一个是默认"
        of={candidates()}
        chosen={props.of.members}
        onChange={(members) => changeDraft({ members })}
      />
      <View class="flex-row items-center gap-3">
        <Text class="text-sm text-foreground">包含节点</Text>
        <Switch
          testID="policy-nodes"
          accessibilityLabel="包含节点"
          checked={props.of.hasNodes}
          onChange={({ checked }) => changeDraft({ hasNodes: checked })}
        />
      </View>
      <If when={props.of.hasNodes}>
        <NodeFields of={props.of} />
      </If>
      <View class="flex-row items-center justify-end gap-2">
        <View class="flex-1">
          <Problem text={policyProblem()?.inDraft ? policyProblem()!.text : ""} />
        </View>
        <Button testID="cancel-policy" label="取消" disabled={savingPolicy()} onPress={closeDraft} />
        <Button
          testID="save-policy"
          variant="primary"
          label={savingPolicy() ? "保存中…" : "保存"}
          busy={savingPolicy()}
          onPress={savePolicy}
        />
      </View>
    </View>
  );
}

/** Which nodes the group holds, and what that comes to. */
function NodeFields(props: { of: Draft }) {
  const names = () => [...new Set([...subscriptions().map((s) => s.name), ...props.of.subscriptions])];
  const found = resource(
    () => ({ pattern: patternOf(props.of), subscriptions: props.of.subscriptions }),
    (filter) =>
      Policies.preview(filter).then(
        (nodes) => ({ nodes, problem: "" }),
        (e) => ({ nodes: [] as string[], problem: message(e) }),
      ),
  );
  const summary = () => {
    const nodes = found()?.nodes ?? [];
    if (!nodes.length) return "现在没有符合的节点";
    const named = nodes.slice(0, NAMED).join("、");
    return `现在有 ${nodes.length} 个节点：${named}${nodes.length > NAMED ? " 等" : ""}`;
  };
  return (
    <>
      <Chips
        id="region"
        title="地区"
        detail="按节点名称识别，都不选就是全部"
        of={REGIONS.map((r) => r.label)}
        chosen={props.of.regions}
        onChange={(regions) => changeDraft({ regions })}
      />
      <Field title="名称包含" detail="可以留空。多个词用 | 隔开，支持正则表达式">
        <TextField
          testID="policy-keyword"
          accessibilityLabel="名称包含"
          placeholder="例如 IPLC|专线"
          value={props.of.keyword}
          onChange={({ value }) => changeDraft({ keyword: value })}
          onSubmit={savePolicy}
        />
      </Field>
      <If when={names().length > 1}>
        <Chips
          id="subscription"
          title="来自订阅"
          detail="都不选就是全部"
          of={names()}
          chosen={props.of.subscriptions}
          onChange={(chosen) => changeDraft({ subscriptions: chosen })}
        />
      </If>
      <If when={found()?.problem} else={<Text class="text-xs text-muted-foreground">{summary()}</Text>}>
        {(problem) => <Problem text={problem()} />}
      </If>
    </>
  );
}

/** Any number of a few things. */
function Chips(props: {
  id: string;
  title: string;
  detail: string;
  of: string[];
  chosen: string[];
  onChange: (chosen: string[]) => void;
}) {
  return (
    <Field title={props.title} detail={props.detail}>
      <View class="flex-row flex-wrap gap-2 pt-1">
        <Each of={props.of} key={(item: string) => item}>
          {(item) => (
            <Option
              testID={`${props.id}-${item()}`}
              selected={props.chosen.includes(item())}
              onPress={() => props.onChange(flip(props.chosen, item()))}
            >
              <Text class="text-sm text-foreground">{targetName(item())}</Text>
            </Option>
          )}
        </Each>
      </View>
    </Field>
  );
}
