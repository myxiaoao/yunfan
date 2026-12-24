// What opens above the rules: a form for a new one, and the question where an address goes.
import { signal, Text, View } from "nsh";
import type { Condition } from "app-native";
import { ruleSets } from "./rule-sets";
import { addRule, findWay, finding, ruleGroups, saving, targetName, targets, way } from "./rules";
import { Button } from "./ui/button";
import { Combobox, TextField } from "./ui/field";
import { onEscape } from "./ui/keys";
import { Dropdown } from "./ui/menu";

const KINDS = [
  { value: "domain_suffix", label: "域名", hint: "example.com，包括它的子域名" },
  { value: "domain", label: "完整域名", hint: "www.example.com，不包括子域名" },
  { value: "domain_keyword", label: "域名包含", hint: "域名中的一段文字，例如 google" },
  { value: "process_name", label: "进程", hint: "进程名，例如 WeChat" },
  { value: "ip_cidr", label: "IP", hint: "IP 或网段，例如 10.0.0.0/8" },
  { value: "port", label: "端口", hint: "443，或 8000-9000 这样的范围" },
];
/** Its value is one of the sets there are. */
const RULE_SET = { value: "rule_set", label: "规则集", hint: "" };

export type Panel = "add" | "lookup" | null;

/** Kept while other pages show, so a look at the log does not cost what was typed. */
export const panel = signal<Panel>(null);
const draft = signal({
  condition: { kind: "domain_suffix", value: "" } as Condition,
  target: "DIRECT",
  note: "",
  group: "",
});
const asked = signal("");

/** Opens the form for a rule in a group. */
export function addTo(group: string) {
  draft.set({ ...draft(), group });
  panel.set("add");
}

/** What a rule matches: the kind, and the value. */
export function ConditionFields(props: { of: Condition; onChange: (next: Condition) => void; onSubmit: () => void }) {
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
      <Dropdown
        testID="rule-kind"
        label={kind()?.label ?? props.of.kind}
        accessibilityLabel={`匹配方式：${kind()?.label ?? props.of.kind}`}
        items={kinds().map((k) => ({
          label: k.label,
          checked: k.value === props.of.kind,
          onSelect: () => change(k.value),
        }))}
      />
      <If
        when={isSet()}
        else={
          <TextField
            testID="rule-value"
            class="flex-1"
            accessibilityLabel="规则内容"
            autoFocus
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

export function AddForm() {
  onEscape(() => panel.set(null));
  // A group goes with its last rule.
  const group = () => (ruleGroups().some((g) => g.name === draft().group) ? draft().group : "");
  const add = async () => {
    const { condition, target, note } = draft();
    if (await addRule({ condition, target, note, group: group() }))
      draft.set({ ...draft(), condition: { ...condition, value: "" }, note: "" });
  };
  const ways = () =>
    targets().map((t) => ({
      label: targetName(t),
      checked: t === draft().target,
      onSelect: () => draft.set({ ...draft(), target: t }),
    }));
  const places = () =>
    [{ name: "" }, ...ruleGroups()].map(({ name }) => ({
      label: name || "最前面，优先匹配",
      checked: name === group(),
      onSelect: () => draft.set({ ...draft(), group: name }),
    }));
  return (
    <View class="gap-2">
      <View class="flex-row items-center gap-2">
        <ConditionFields
          of={draft().condition}
          onChange={(condition) => draft.set({ ...draft(), condition })}
          onSubmit={add}
        />
        <Dropdown
          label={targetName(draft().target)}
          accessibilityLabel={`走 ${targetName(draft().target)}`}
          disabled={saving()}
          items={ways()}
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
        <Dropdown
          testID="new-group"
          label={group() || "放在最前面"}
          accessibilityLabel={`分组：${group() || "放在最前面"}`}
          disabled={saving()}
          items={places()}
        />
        <Button testID="add-rule" variant="primary" label="添加" busy={saving()} onPress={add} />
      </View>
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
        <Button
          testID="find-way"
          variant="primary"
          label={finding() ? "查询中…" : "查询"}
          busy={finding()}
          onPress={() => findWay(asked())}
        />
      </View>
      <If when={way()}>
        {(found) => (
          <Text testID="way" class="px-1 text-sm text-foreground select-text">
            {`命中「${found().condition}」，走 ${found().path.map(targetName).join(" → ")}`}
          </Text>
        )}
      </If>
    </View>
  );
}
