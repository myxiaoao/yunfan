// The routing rules: the first one that matches decides.
import { List, signal, Text, View } from "nsh";
import { Button, Input } from "nsh/base";
import { Menu } from "nsh/desktop";
import type { Rule } from "app-native";
import { Action, Choice, Empty, FIELD, Search } from "./controls";
import {
  addRule,
  openRules,
  removeRule,
  rules,
  rulesProblem,
  saving,
  setTarget,
  targetName,
  targets,
  type Kind,
} from "./rules";

const KINDS: { kind: Kind; label: string; hint: string }[] = [
  { kind: "domain_suffix", label: "域名", hint: "example.com，包括它的子域名" },
  { kind: "process_name", label: "进程", hint: "进程名，例如 WeChat" },
  { kind: "ip_cidr", label: "IP", hint: "IP 或网段，例如 10.0.0.0/8" },
];

const search = signal("");

export function RulesPage() {
  openRules();
  const shown = () => {
    const wanted = search().trim().toLowerCase();
    return rules().filter((r) => `${r.condition} ${targetName(r.target)} ${r.target}`.toLowerCase().includes(wanted));
  };
  return (
    <View class="flex-1 gap-3">
      <View class="gap-3 px-4">
        <AddForm />
        <View class="flex-row items-center gap-3">
          <Search value={search()} placeholder="搜索规则" onChange={(v) => search.set(v)} />
          <Text class="text-sm text-muted-foreground">{saving() ? "保存中…" : `${shown().length} 条，从上往下匹配`}</Text>
        </View>
        <If when={rulesProblem() !== ""}>
          <Text class="text-sm text-destructive">{rulesProblem()}</Text>
        </If>
      </View>
      <List
        class="flex-1"
        each={shown()}
        estimatedItemSize={40}
        keyExtractor={(r: Rule) => r.key}
        empty={<Empty text="没有符合的规则" />}
      >
        {(rule: () => Rule) => <RuleRow of={rule()} />}
      </List>
    </View>
  );
}

function AddForm() {
  const kind = signal<Kind>("domain_suffix");
  const value = signal("");
  const target = signal("DIRECT");
  const add = async () => {
    if (await addRule(kind(), value(), target())) value.set("");
  };
  return (
    <View class="flex-row items-center gap-2">
      <Each of={KINDS} key={(k: (typeof KINDS)[number]) => k.kind}>
        {(k) => (
          <Choice testID={`kind-${k().kind}`} label={k().label} chosen={kind() === k().kind} onPress={() => kind.set(k().kind)} />
        )}
      </Each>
      <Input
        testID="rule-value"
        class={`flex-1 ${FIELD}`}
        placeholder={KINDS.find((k) => k.kind === kind())?.hint}
        value={value()}
        onChange={(e) => value.set(e.value)}
        onSubmit={add}
      />
      <TargetButton
        target={target()}
        onPress={() => Menu.popup(targets().map((t) => ({ label: targetName(t), checked: t === target(), onSelect: () => target.set(t) })))}
      />
      <Action testID="add-rule" kind="primary" label="添加" disabled={saving()} onPress={add} />
    </View>
  );
}

function RuleRow(props: { of: Rule }) {
  // The last rule takes everything left: it can go elsewhere, but not away.
  const isFinal = () => props.of.key === "final";
  const choose = () => {
    const { key, target } = props.of;
    const choices = targets().filter((t) => !isFinal() || t !== "REJECT");
    void Menu.popup([
      ...choices.map((t) => ({ label: targetName(t), checked: t === target, onSelect: () => void setTarget(key, t) })),
      { type: "separator" },
      { label: "删除规则", destructive: true, disabled: isFinal(), onSelect: () => void removeRule(key) },
    ]);
  };
  return (
    <View class="flex-row items-center gap-3 px-4 py-1">
      <Text class="flex-1 truncate text-sm text-foreground">{props.of.condition}</Text>
      <TargetButton target={props.of.target} onPress={choose} />
    </View>
  );
}

function TargetButton(props: { target: string; onPress: () => void }) {
  return (
    <Button disabled={saving()} onPress={props.onPress} class="rounded-md bg-secondary px-3 py-1.5 active:opacity-70 disabled:opacity-50">
      <Text class="text-sm text-secondary-foreground">{`${targetName(props.target)} ▾`}</Text>
    </Button>
  );
}
