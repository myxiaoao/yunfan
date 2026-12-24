// The routing rules: find, add, change, move and remove them, and see which one an address meets.
import { linkedSignal, List, signal, Text, View } from "nsh";
import type { MenuItem } from "nsh/desktop";
import type { Rule } from "app-native";
import {
  addRule,
  editRule,
  findWay,
  finding,
  moveRule,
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
import { Button } from "./ui/button";
import { Choices } from "./ui/choice";
import { SearchField, TextField } from "./ui/field";
import { Empty, Problem } from "./ui/layout";
import { Dropdown } from "./ui/menu";

const KINDS: { value: Kind; label: string; hint: string; testID: string }[] = [
  { value: "domain_suffix", label: "域名", hint: "example.com，包括它的子域名", testID: "kind-domain_suffix" },
  { value: "process_name", label: "进程", hint: "进程名，例如 WeChat", testID: "kind-process_name" },
  { value: "ip_cidr", label: "IP", hint: "IP 或网段，例如 10.0.0.0/8", testID: "kind-ip_cidr" },
];

const search = signal("");

export function RulesPage() {
  /** The rule the form changes; without one it adds. */
  const editing = signal<Rule | null>(null);
  const shown = () => {
    const wanted = search().trim().toLowerCase();
    return rules().filter((r) => `${r.condition} ${targetName(r.target)} ${r.target}`.toLowerCase().includes(wanted));
  };
  return (
    <View class="flex-1 gap-3">
      <View class="gap-3 px-4">
        <If when={editing()} else={<RuleForm onDone={() => {}} />}>
          {(rule) => <RuleForm of={rule()} onDone={() => editing.set(null)} />}
        </If>
        <Lookup />
        <View class="flex-row items-center gap-3">
          <SearchField value={search()} placeholder="搜索规则" onChange={({ value }) => search.set(value)} />
          <Text class="text-sm text-muted-foreground">
            {saving() ? "保存中…" : `${shown().length} 条，从上往下匹配`}
          </Text>
        </View>
        <Problem text={rulesProblem()} />
      </View>
      <List
        class="flex-1"
        each={shown()}
        estimatedItemSize={40}
        keyExtractor={(r: Rule) => r.key}
        empty={<Empty text="没有符合的规则" />}
      >
        {(rule: () => Rule) => <RuleRow of={rule()} onEdit={() => editing.set(rule())} />}
      </List>
    </View>
  );
}

/** Adds a rule, or changes what `of` matches. */
function RuleForm(props: { of?: Rule; onDone: () => void }) {
  const kind = linkedSignal(() => (props.of?.simple?.kind as Kind | undefined) ?? "domain_suffix");
  const value = linkedSignal(() => props.of?.simple?.value ?? "");
  const target = signal("DIRECT");
  const save = async () => {
    const rule = props.of;
    const saved = rule ? await editRule(rule.key, kind(), value()) : await addRule(kind(), value(), target());
    if (!saved) return;
    value.set("");
    props.onDone();
  };
  const choices = () =>
    targets().map((t) => ({ label: targetName(t), checked: t === target(), onSelect: () => target.set(t) }));
  return (
    <View class="flex-row items-center gap-2">
      <Choices accessibilityLabel="匹配方式" of={KINDS} value={kind()} onChange={(e) => kind.set(e.value)} />
      <TextField
        testID="rule-value"
        class="flex-1"
        accessibilityLabel="规则内容"
        placeholder={KINDS.find((k) => k.value === kind())?.hint}
        value={value()}
        onChange={(e) => value.set(e.value)}
        onSubmit={save}
      />
      <If
        when={props.of}
        else={
          <Dropdown
            label={targetName(target())}
            accessibilityLabel={`走 ${targetName(target())}`}
            disabled={saving()}
            items={choices()}
          />
        }
      >
        <Button testID="cancel-rule" label="取消" onPress={props.onDone} />
      </If>
      <Button testID="add-rule" variant="primary" label={props.of ? "保存" : "添加"} busy={saving()} onPress={save} />
    </View>
  );
}

/** Asks the kernel where an address goes. */
function Lookup() {
  const text = signal("");
  return (
    <View class="gap-1">
      <View class="flex-row items-center gap-2">
        <TextField
          testID="lookup"
          class="flex-1"
          accessibilityLabel="要查询的地址"
          placeholder="输入网址、域名或 IP，看它会走哪条规则"
          value={text()}
          onChange={(e) => text.set(e.value)}
          onSubmit={() => findWay(text())}
        />
        <Button
          testID="find-way"
          label={finding() ? "查询中…" : "查询"}
          busy={finding()}
          onPress={() => findWay(text())}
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

function RuleRow(props: { of: Rule; onEdit: () => void }) {
  // The last rule takes everything left: it can go elsewhere, but not away.
  const isFinal = () => props.of.key === "final";
  const choices = () => {
    const { key, target } = props.of;
    return targets()
      .filter((t) => !isFinal() || t !== "REJECT")
      .map((t) => ({ label: targetName(t), checked: t === target, onSelect: () => void setTarget(key, t) }));
  };
  const actions = (): MenuItem[] => {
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
    return [
      { label: "修改条件", disabled: !simple, onSelect: props.onEdit },
      { type: "separator" },
      move("上移", at <= 0, others[at - 1]?.key),
      move("下移", at >= last, others[at + 2]?.key),
      move("移到最前", at <= 0, others[0]?.key),
      move("移到最后", at >= last),
      { type: "separator" },
      { label: "删除", destructive: true, onSelect: () => void removeRule(key) },
    ];
  };
  return (
    <View class="flex-row items-center gap-2 px-4 py-1">
      <Text class="flex-1 truncate text-sm text-foreground">{props.of.condition}</Text>
      <Dropdown
        label={targetName(props.of.target)}
        accessibilityLabel={`${props.of.condition} 走 ${targetName(props.of.target)}`}
        disabled={saving()}
        items={choices()}
      />
      <Dropdown
        testID={`more-${props.of.condition}`}
        accessibilityLabel={`${props.of.condition} 的更多操作`}
        disabled={saving() || isFinal()}
        items={actions()}
      />
    </View>
  );
}
