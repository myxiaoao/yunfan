// What opens above the rules: a form for a new one, and the question where an address goes.
import { signal, Text, View } from "nsh";
import type { Condition } from "app-native";
import { addRule, findWay, finding, ruleGroups, saving, targetName, targets, way, type Kind } from "./rules";
import { Button } from "./ui/button";
import { Choices } from "./ui/choice";
import { TextField } from "./ui/field";
import { Dropdown } from "./ui/menu";

const KINDS: { value: Kind; label: string; hint: string; testID: string }[] = [
  { value: "domain_suffix", label: "域名", hint: "example.com，包括它的子域名", testID: "kind-domain_suffix" },
  { value: "process_name", label: "进程", hint: "进程名，例如 WeChat", testID: "kind-process_name" },
  { value: "ip_cidr", label: "IP", hint: "IP 或网段，例如 10.0.0.0/8", testID: "kind-ip_cidr" },
];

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
  return (
    <>
      <Choices
        accessibilityLabel="匹配方式"
        of={KINDS}
        value={props.of.kind as Kind}
        onChange={({ value }) => props.onChange({ kind: value, value: props.of.value })}
      />
      <TextField
        testID="rule-value"
        class="flex-1"
        accessibilityLabel="规则内容"
        autoFocus
        placeholder={KINDS.find((k) => k.value === props.of.kind)?.hint}
        value={props.of.value}
        onChange={({ value }) => props.onChange({ kind: props.of.kind, value })}
        onSubmit={props.onSubmit}
      />
    </>
  );
}

export function AddForm() {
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
