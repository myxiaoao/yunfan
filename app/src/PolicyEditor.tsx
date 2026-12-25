// A policy group while it changes: its name, how it chooses, and what it chooses from.
import { resource, View } from "nsh";
import { Policies } from "app-native";
import { countryName } from "./countries";
import { exitCountries } from "./exits";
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
  type Choice,
  type Draft,
} from "./policies";
import { targetName } from "./rules";
import { subscriptions } from "./subscriptions";
import { Button, Option, Options } from "./ui/button";
import { Choices, Switch } from "./ui/choice";
import { Field, TextField } from "./ui/field";
import { onEscape } from "./ui/keys";
import { Label } from "./ui/label";
import { Problem } from "./ui/layout";
import { Card } from "./ui/surface";

const WAYS: { value: Choice; label: string; testID: string }[] = [
  { value: "user", label: "手动选择", testID: "policy-by-hand" },
  { value: "delay", label: "延迟最低", testID: "policy-by-delay" },
  { value: "speed", label: "下载最快", testID: "policy-by-speed" },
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
    <Card editor class="gap-4 p-3">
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
          value={props.of.choice}
          onChange={({ value }) => changeDraft({ choice: value })}
        />
      </View>
      <If when={props.of.choice === "speed"}>
        <Label kind="note">
          每小时让延迟最低的 4 个节点各下载 1 MB 来比较，明显更快才切换。每天约用 100 MB 节点流量。
        </Label>
      </If>
      <Chips
        id="include"
        title="包含的策略组"
        detail="按选择的顺序排列，第一个是默认。"
        of={candidates()}
        chosen={props.of.members}
        onChange={(members) => changeDraft({ members })}
      />
      <View class="flex-row items-center gap-3">
        <Label>包含节点</Label>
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
        <Button testID="save-policy" variant="primary" label="保存" busy={savingPolicy()} onPress={savePolicy} />
      </View>
    </Card>
  );
}

/** Which nodes the group holds, and what that comes to. */
function NodeFields(props: { of: Draft }) {
  const names = () => [...new Set([...subscriptions().map((s) => s.name), ...props.of.subscriptions])];
  const countries = () => [...new Set([...exitCountries().map((c) => c.country), ...props.of.countries])];
  const found = resource(
    () => ({ pattern: patternOf(props.of), subscriptions: props.of.subscriptions, countries: props.of.countries }),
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
        title="名称中的地区"
        detail="都不选就是全部。"
        of={REGIONS.map((r) => r.label)}
        chosen={props.of.regions}
        onChange={(regions) => changeDraft({ regions })}
      />
      <If
        when={countries().length}
        else={<Label kind="note">在“…”里检测出口和服务后，还可以按节点实际所在的国家选择。</Label>}
      >
        <Chips
          id="country"
          title="实测出口"
          detail="按检测到的出口国家，都不选就是全部。没有检测过的节点不会加入。"
          of={countries()}
          nameOf={countryName}
          chosen={props.of.countries}
          onChange={(chosen) => changeDraft({ countries: chosen })}
        />
      </If>
      <Field title="名称包含" detail="可以留空。多个词用 | 隔开，支持正则表达式。">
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
          detail="都不选就是全部。"
          of={names()}
          chosen={props.of.subscriptions}
          onChange={(chosen) => changeDraft({ subscriptions: chosen })}
        />
      </If>
      <If when={found()?.problem} else={<Label kind="note">{summary()}</Label>}>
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
  /** What one says (the name of what a rule can lead to). */
  nameOf?: (item: string) => string;
  chosen: string[];
  onChange: (chosen: string[]) => void;
}) {
  return (
    <Field title={props.title} detail={props.detail}>
      <Options accessibilityLabel={props.title}>
        <Each of={props.of} key={(item: string) => item}>
          {(item) => (
            <Option
              testID={`${props.id}-${item()}`}
              selected={props.chosen.includes(item())}
              onPress={() => props.onChange(flip(props.chosen, item()))}
            >
              <Label>{(props.nameOf ?? targetName)(item())}</Label>
            </Option>
          )}
        </Each>
      </Options>
    </Field>
  );
}
