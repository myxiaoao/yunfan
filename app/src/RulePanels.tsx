// What opens above the rules: a form for a new one, and the question where an address goes.
import { signal, View } from "nsh";
import type { Condition } from "app-native";
import { ruleSets } from "./rule-sets";
import { RightsNotice } from "./RulesTabs";
import { addRule, findWay, finding, ruleGroups, saving, targetName, targets, way } from "./rules";
import { Button } from "./ui/button";
import { TextField } from "./ui/field";
import { onEscape } from "./ui/keys";
import { Label } from "./ui/label";
import { glide } from "./ui/motion";
import { Combobox, Select } from "./ui/select";

const KINDS = [
  { value: "domain_suffix", label: "域名", hint: "example.com，包括它的子域名" },
  { value: "domain", label: "完整域名", hint: "www.example.com，不包括子域名" },
  { value: "domain_keyword", label: "域名包含", hint: "域名中的一段文字，例如 google" },
  { value: "process_name", label: "软件", hint: "进程名，例如 WeChat" },
  { value: "ip_cidr", label: "IP", hint: "IP 或网段，例如 10.0.0.0/8" },
  { value: "port", label: "端口", hint: "443，或 8000-9000 这样的范围" },
];
/** Its value is one of the sets there are. */
const RULE_SET = { value: "rule_set", label: "规则集", hint: "" };

/** How long a new rule stays. */
const TIMES: { value: number | null; label: string }[] = [
  { value: null, label: "一直有效" },
  { value: 60, label: "1 小时" },
  { value: 8 * 60, label: "8 小时" },
  { value: 24 * 60, label: "1 天" },
  { value: 7 * 24 * 60, label: "7 天" },
];

export type Panel = "add" | "lookup" | null;

/** Kept while other pages show, so a look at the log does not cost what was typed. */
export const panel = signal<Panel>(null);
const draft = signal({
  condition: { kind: "domain_suffix", value: "" } as Condition,
  target: "DIRECT",
  note: "",
  group: "",
  minutes: null as number | null,
});
const asked = signal("");

/** Opens the form for a rule in a group. */
export function addTo(group: string) {
  glide();
  draft.set({ ...draft(), group });
  panel.set("add");
}

/** What a rule matches: the kind, and the value. */
export function ConditionFields(props: {
  of: Condition;
  /** Whether it leaves the keyboard where it is, as one of several does. */
  quiet?: boolean;
  onChange: (next: Condition) => void;
  onSubmit: () => void;
}) {
  const kinds = () => (ruleSets().length ? [...KINDS, RULE_SET] : KINDS);
  const kind = () => kinds().find((k) => k.value === props.of.kind);
  const isSet = () => props.of.kind === RULE_SET.value;
  const change = (next: string) => {
    // The name of a set is no domain, nor the other way round.
    const keeps = isSet() === (next === RULE_SET.value);
    props.onChange({ kind: next, value: keeps ? props.of.value : "" });
  };
  return (
    <>
      <Select
        testID="rule-kind"
        align="start"
        accessibilityLabel="匹配方式"
        of={kinds()}
        value={props.of.kind}
        other={props.of.kind}
        onChange={({ value }) => change(value)}
      />
      <If
        when={isSet()}
        else={
          <TextField
            testID="rule-value"
            class="flex-1"
            accessibilityLabel="规则内容"
            autoFocus={!props.quiet}
            placeholder={kind()?.hint}
            value={props.of.value}
            onChange={({ value }) => props.onChange({ kind: props.of.kind, value })}
            onSubmit={props.onSubmit}
          />
        }
      >
        <Combobox
          class="flex-1"
          testID="rule-set"
          inputTestID="rule-set-search"
          accessibilityLabel="规则集"
          placeholder="选择规则集，可以输入名称查找"
          items={ruleSets().map((s) => ({ value: s.name, title: s.name }))}
          value={props.of.value}
          onChange={({ value }) => props.onChange({ kind: props.of.kind, value })}
          empty="没有这个规则集"
        />
      </If>
    </>
  );
}

/** Whether a rule looks at the program. */
export const isAboutProgram = (condition: Condition | null | undefined) => condition?.kind === "process_name";

export function AddForm() {
  onEscape(() => panel.set(null));
  // A group goes with its last rule.
  const group = () => (ruleGroups().some((g) => g.name === draft().group) ? draft().group : "");
  const add = async () => {
    const { condition, target, note, minutes } = draft();
    if (await addRule({ condition, target, note, group: group(), minutes }))
      draft.set({ ...draft(), condition: { ...condition, value: "" }, note: "" });
  };
  const places = () => [
    { value: "", label: "放在最前面" },
    ...ruleGroups().map(({ name }) => ({ value: name, label: name })),
  ];
  return (
    <View class="gap-2">
      <View class="flex-row items-center gap-2">
        <ConditionFields
          of={draft().condition}
          onChange={(condition) => draft.set({ ...draft(), condition })}
          onSubmit={add}
        />
        <Select
          testID="new-target"
          accessibilityLabel="去向"
          disabled={saving()}
          of={targets().map((t) => ({ value: t, label: targetName(t) }))}
          value={draft().target}
          other={targetName(draft().target)}
          onChange={({ value }) => draft.set({ ...draft(), target: value })}
        />
      </View>
      <View class="flex-row items-center gap-2">
        <TextField
          testID="new-note"
          class="flex-1"
          accessibilityLabel="备注"
          placeholder="备注，可以留空"
          value={draft().note}
          onChange={({ value }) => draft.set({ ...draft(), note: value })}
          onSubmit={add}
        />
        <Select
          testID="new-time"
          accessibilityLabel="有效期"
          disabled={saving()}
          of={TIMES}
          value={draft().minutes}
          onChange={({ value }) => draft.set({ ...draft(), minutes: value })}
        />
        {/* One that ends is with its like, before all others. */}
        <If when={draft().minutes === null}>
          <Select
            testID="new-group"
            accessibilityLabel="分组"
            disabled={saving()}
            of={places()}
            value={group()}
            onChange={({ value }) => draft.set({ ...draft(), group: value })}
          />
        </If>
        <Button testID="add-rule" variant="primary" label="添加" busy={saving()} onPress={add} />
      </View>
      <If when={isAboutProgram(draft().condition)}>
        <RightsNotice />
      </If>
    </View>
  );
}

/** Asks the kernel where an address goes. */
export function Lookup() {
  onEscape(() => panel.set(null));
  return (
    <View class="gap-1">
      <View class="flex-row items-center gap-2">
        <TextField
          testID="lookup"
          class="flex-1"
          accessibilityLabel="要查询的地址"
          placeholder="网址、域名或 IP，例如 github.com"
          autoFocus
          value={asked()}
          onChange={({ value }) => asked.set(value)}
          onSubmit={() => findWay(asked())}
        />
        <Button testID="find-way" variant="primary" label="查询" busy={finding()} onPress={() => findWay(asked())} />
      </View>
      <If when={way()}>
        {(found) => (
          <Label testID="way" class="px-1 select-text" live>
            {`命中「${found().condition}」，走 ${found().path.map(targetName).join(" → ")}`}
          </Label>
        )}
      </If>
    </View>
  );
}
