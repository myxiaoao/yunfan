// The routing rules: find, add, change, move and remove them, and see which one an address meets.
import { List, signal, Text, View } from "nsh";
import { Input } from "nsh/base";
import { Menu } from "nsh/desktop";
import type { Rule } from "app-native";
import { Action, Choice, Empty, FIELD, MenuButton, Search } from "./controls";
import {
  addRule,
  editRule,
  findWay,
  finding,
  moveRule,
  openRules,
  removeRule,
  rules,
  rulesProblem,
  saving,
  setTarget,
  targetName,
  targets,
  way,
  type Kind,
} from "./rules";

const KINDS: { kind: Kind; label: string; hint: string }[] = [
  { kind: "domain_suffix", label: "域名", hint: "example.com，包括它的子域名" },
  { kind: "process_name", label: "进程", hint: "进程名，例如 WeChat" },
  { kind: "ip_cidr", label: "IP", hint: "IP 或网段，例如 10.0.0.0/8" },
];

const search = signal("");
/** The rule the form changes; without one it adds. */
const editing = signal<Rule | null>(null);
const kind = signal<Kind>("domain_suffix");
const value = signal("");

export function RulesPage() {
  openRules();
  editing.set(null);
  way.set(null);
  const shown = () => {
    const wanted = search().trim().toLowerCase();
    return rules().filter((r) => `${r.condition} ${targetName(r.target)} ${r.target}`.toLowerCase().includes(wanted));
  };
  return (
    <View class="flex-1 gap-3">
      <View class="gap-3 px-4">
        <RuleForm />
        <Lookup />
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

function RuleForm() {
  const target = signal("DIRECT");
  const close = () => {
    editing.set(null);
    value.set("");
  };
  const save = async () => {
    const rule = editing();
    const saved = rule ? await editRule(rule.key, kind(), value()) : await addRule(kind(), value(), target());
    if (saved) close();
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
        onSubmit={save}
      />
      <If when={!editing()}>
        <MenuButton
          label={targetName(target())}
          disabled={saving()}
          onPress={() => Menu.popup(targets().map((t) => ({ label: targetName(t), checked: t === target(), onSelect: () => target.set(t) })))}
        />
      </If>
      <If when={!!editing()}>
        <Action testID="cancel-rule" label="取消" onPress={close} />
      </If>
      <Action testID="add-rule" kind="primary" label={editing() ? "保存" : "添加"} disabled={saving()} onPress={save} />
    </View>
  );
}

/** Asks the kernel where an address goes. */
function Lookup() {
  const text = signal("");
  return (
    <View class="gap-1">
      <View class="flex-row items-center gap-2">
        <Input
          testID="lookup"
          class={`flex-1 ${FIELD}`}
          placeholder="输入网址、域名或 IP，看它会走哪条规则"
          value={text()}
          onChange={(e) => text.set(e.value)}
          onSubmit={() => findWay(text())}
        />
        <Action testID="find-way" label={finding() ? "查询中…" : "查询"} disabled={finding()} onPress={() => findWay(text())} />
      </View>
      <If when={way() !== null}>
        <Text testID="way" class="px-1 text-sm text-foreground select-text">
          {`命中「${way()?.condition}」，走 ${way()?.path.map(targetName).join(" → ")}`}
        </Text>
      </If>
    </View>
  );
}

function RuleRow(props: { of: Rule }) {
  // The last rule takes everything left: it can go elsewhere, but not away.
  const isFinal = () => props.of.key === "final";
  const choose = () => {
    const { key, target } = props.of;
    const choices = targets().filter((t) => !isFinal() || t !== "REJECT");
    void Menu.popup(choices.map((t) => ({ label: targetName(t), checked: t === target, onSelect: () => void setTarget(key, t) })));
  };
  const edit = () => {
    const { simple } = props.of;
    if (!simple) return;
    editing.set(props.of);
    kind.set(simple.kind as Kind);
    value.set(simple.value);
  };
  const more = () => {
    const { key, simple } = props.of;
    // All but the last rule, whose place is fixed; a search hides some of them, but not their order.
    const others = rules().filter((r) => r.key !== "final");
    const at = others.findIndex((r) => r.key === key);
    const last = others.length - 1;
    const move = (label: string, disabled: boolean, before?: string) => ({
      label,
      disabled,
      onSelect: () => void moveRule(key, before ?? null),
    });
    void Menu.popup([
      { label: "修改条件", disabled: !simple, onSelect: edit },
      { type: "separator" },
      move("上移", at <= 0, others[at - 1]?.key),
      move("下移", at >= last, others[at + 2]?.key),
      move("移到最前", at <= 0, others[0]?.key),
      move("移到最后", at >= last),
      { type: "separator" },
      { label: "删除规则", destructive: true, onSelect: () => void removeRule(key) },
    ]);
  };
  return (
    <View class="flex-row items-center gap-2 px-4 py-1">
      <Text class="flex-1 truncate text-sm text-foreground">{props.of.condition}</Text>
      <MenuButton label={targetName(props.of.target)} disabled={saving()} onPress={choose} />
      <Action testID={`more-${props.of.condition}`} label="⋯" disabled={saving() || isFinal()} onPress={more} />
    </View>
  );
}
