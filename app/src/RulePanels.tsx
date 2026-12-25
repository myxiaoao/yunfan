// What opens above the rules: a form for a new one, and the question where an address goes.
import { signal, View } from "nsh";
import type { Condition } from "app-native";
import { SERVICES } from "./common";
import { ruleSets } from "./rule-sets";
import { RightsNotice } from "./RulesTabs";
import { setRulesView } from "./navigation";
import { mainWay } from "./kernel";
import {
  addRule,
  addRules,
  finding,
  findWay,
  MANY_KINDS,
  refuse,
  ruleGroups,
  saving,
  SERVICE,
  targetName,
  targets,
  way,
} from "./rules";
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
  { value: "process_name", label: "软件", hint: "WeChat.app 包括它的辅助程序，也可以写进程名，例如 curl" },
  { value: "ip_cidr", label: "IP", hint: "IP 或网段，例如 10.0.0.0/8" },
  { value: "port", label: "端口", hint: "443，或 8000-9000 这样的范围" },
];
const COMMON = { value: SERVICE, label: "常用服务", hint: "" };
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
/** What alone the list of rules shows: those never met, or those of one group. */
export const only = signal<"idle" | { group: string } | null>(null);
const draft = signal({
  condition: { kind: "domain_suffix", value: "" } as Condition,
  target: "DIRECT",
  note: "",
  group: "",
  /** The name of a group that comes with this rule, while there is to be one. */
  newGroup: null as string | null,
  minutes: null as number | null,
  /** Whether several values are put in, and the name of the set they become, or empty for a rule each. */
  many: false,
  set: "",
});
/** What stands among the groups and is none. No name begins like these. */
const NEW_GROUP = "\nnew";
const ALL_GROUPS = "\nall";
const asked = signal("");

/** Opens the form for a rule in a group. */
export function addTo(group: string) {
  openForm({ group, newGroup: null });
}

/** Opens the form for a rule that begins a group: there is none without a rule. */
export function addGroup() {
  openForm({ newGroup: "" });
}

function openForm(part: Partial<ReturnType<typeof draft>>) {
  glide();
  // The new one would be out of sight.
  only.set(null);
  // One that ends is in no group of the user's.
  draft.set({ ...draft(), ...part, minutes: null });
  panel.set("add");
  setRulesView("rules");
}

/** Shows the rules of one group. */
export function seeGroup(group: string) {
  only.set({ group });
  setRulesView("rules");
}

/** Goes on with a group under its new name. */
export function followGroup(old: string, name: string) {
  if (draft().group === old) draft.set({ ...draft(), group: name });
  const now = only();
  if (now && now !== "idle" && now.group === old) only.set({ group: name });
}

/** What a rule matches: the kind, and the value. */
export function ConditionFields(props: {
  of: Condition;
  /** Whether it leaves the keyboard where it is, as one of several does. */
  quiet?: boolean;
  /** Whether it can also be a common service, whose sets are then downloaded. */
  services?: boolean;
  /** Whether several values can be put in, one to a line. */
  many?: boolean;
  onChange: (next: Condition) => void;
  onSubmit: () => void;
}) {
  const kinds = () => [...(props.services ? [COMMON] : []), ...KINDS, ...(ruleSets().length ? [RULE_SET] : [])];
  const isTyped = (kind: string) => KINDS.some((k) => k.value === kind);
  const kind = () => kinds().find((k) => k.value === props.of.kind);
  const isSet = () => props.of.kind === RULE_SET.value;
  const change = (next: string) => {
    // The name of a set is no domain, nor the other way round.
    const keeps = isTyped(props.of.kind) && isTyped(next);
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
      <If when={props.of.kind === SERVICE}>
        <Select
          testID="rule-service"
          fill
          align="start"
          accessibilityLabel="服务"
          of={SERVICES.map((s) => ({ value: s.label, label: s.label }))}
          value={props.of.value}
          other="选择服务"
          onChange={({ value }) => props.onChange({ kind: props.of.kind, value })}
        />
      </If>
      <If when={isSet() || isTyped(props.of.kind)}>
        <If
          when={isSet()}
          else={
            <TextField
              testID="rule-value"
              class="flex-1"
              accessibilityLabel="规则内容"
              autoFocus={!props.quiet}
              multiline={props.many}
              autoCorrect={false}
              placeholder={props.many ? "每行一个，也可以用逗号或空格隔开" : kind()?.hint}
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
  const isNew = () => draft().newGroup !== null && draft().minutes === null;
  const canBeMany = () => MANY_KINDS.includes(draft().condition.kind);
  const isMany = () => draft().many && canBeMany();
  const match = (condition: Condition) => {
    const service = condition.kind === SERVICE && SERVICES.find((s) => s.label === condition.value);
    if (!service) return draft.set({ ...draft(), condition });
    // The others only work through a node.
    const isDirect = draft().target === "DIRECT";
    const target = service.direct ? "DIRECT" : isDirect && mainWay() ? mainWay() : draft().target;
    draft.set({ ...draft(), condition, target });
  };
  const add = async () => {
    const { condition, target, note, minutes, newGroup } = draft();
    const name = isNew() ? newGroup!.trim() : group();
    if (isNew() && !name) return void refuse("请填写新分组的名称");
    const rule = { condition, target, note, group: name, minutes };
    if (await (isMany() ? addRules(rule, draft().set) : addRule(rule)))
      // The next one goes beside it.
      draft.set({ ...draft(), condition: { ...condition, value: "" }, note: "", group: name, newGroup: null, set: "" });
  };
  const places = () => [
    { value: "", label: "放在最前面" },
    ...ruleGroups().map(({ name }) => ({ value: name, label: name })),
    { value: NEW_GROUP, label: "新分组…" },
    ...(ruleGroups().length ? [{ value: ALL_GROUPS, label: "管理分组…" }] : []),
  ];
  const place = (value: string) => {
    if (value === ALL_GROUPS) return setRulesView("groups");
    if (value === NEW_GROUP) return draft.set({ ...draft(), newGroup: draft().newGroup ?? "" });
    draft.set({ ...draft(), group: value, newGroup: null });
  };
  return (
    <View class="gap-2">
      <View class="flex-row items-center gap-2">
        <ConditionFields services of={draft().condition} many={isMany()} onChange={match} onSubmit={add} />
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
            value={isNew() ? NEW_GROUP : group()}
            onChange={({ value }) => place(value)}
          />
        </If>
        <If when={isNew()}>
          <TextField
            testID="new-group-name"
            class="w-48"
            accessibilityLabel="新分组的名称"
            placeholder="新分组的名称"
            autoFocus
            value={draft().newGroup ?? ""}
            onChange={({ value }) => draft.set({ ...draft(), newGroup: value })}
            onSubmit={add}
          />
        </If>
        <Button testID="add-rule" variant="primary" label="添加" busy={saving()} onPress={add} />
      </View>
      <If when={canBeMany()}>
        <View class="flex-row items-center gap-2">
          <Button
            testID="add-many"
            label={isMany() ? "只添加一个" : "添加多个"}
            onPress={() => {
              glide();
              draft.set({ ...draft(), many: !draft().many });
            }}
          />
          <If when={isMany()}>
            <TextField
              testID="new-set-name"
              class="flex-1"
              accessibilityLabel="规则集名称"
              placeholder="规则集名称，可以留空；填写后合成一个规则集，只占一条规则"
              value={draft().set}
              onChange={({ value }) => draft.set({ ...draft(), set: value })}
              onSubmit={add}
            />
          </If>
        </View>
      </If>
      <If when={draft().condition.kind === SERVICE}>
        <Label kind="note">第一次使用时会从 MetaCubeX 的规则库下载这个服务的规则集，现有连接会断开一次。</Label>
      </If>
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
