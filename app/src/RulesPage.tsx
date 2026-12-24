// The routing rules: find, add, change, move and remove them, and see which one an address meets.
import { List, signal, Text, View } from "nsh";
import type { MenuItem } from "nsh/desktop";
import type { Rule } from "app-native";
import {
  addRule,
  done,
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
  undoRemove,
  way,
  type Kind,
} from "./rules";
import { Button } from "./ui/button";
import { Choices } from "./ui/choice";
import { SearchField, TextField } from "./ui/field";
import { Empty, Problem } from "./ui/layout";
import { Dropdown } from "./ui/menu";
import { Notice } from "./ui/notice";

const KINDS: { value: Kind; label: string; hint: string; testID: string }[] = [
  { value: "domain_suffix", label: "域名", hint: "example.com，包括它的子域名", testID: "kind-domain_suffix" },
  { value: "process_name", label: "进程", hint: "进程名，例如 WeChat", testID: "kind-process_name" },
  { value: "ip_cidr", label: "IP", hint: "IP 或网段，例如 10.0.0.0/8", testID: "kind-ip_cidr" },
];

type Panel = "add" | "lookup" | null;

/** Kept while other pages show, so a look at the log does not cost what was typed. */
const search = signal("");
const panel = signal<Panel>(null);
const added = signal({ kind: "domain_suffix" as Kind, value: "", target: "DIRECT" });
const asked = signal("");
/** The rule that changes, by its key, and what it is to match. */
const editing = signal<{ key: string; kind: Kind; value: string } | null>(null);

export function RulesPage() {
  const shown = () => {
    const wanted = search().trim().toLowerCase();
    return rules().filter((r) => `${r.condition} ${targetName(r.target)} ${r.target}`.toLowerCase().includes(wanted));
  };
  const flip = (next: Panel) => panel.set(panel() === next ? null : next);
  return (
    <View class="flex-1 gap-3">
      <View class="gap-3 px-4">
        <View class="flex-row items-center gap-2">
          <SearchField value={search()} placeholder="搜索规则" onChange={({ value }) => search.set(value)} />
          <Text class="px-1 text-sm text-muted-foreground tabular-nums">
            {saving() ? "保存中…" : `${shown().length} 条，从上往下匹配`}
          </Text>
          <Button
            testID="open-lookup"
            label="查询走向"
            expanded={panel() === "lookup"}
            onPress={() => flip("lookup")}
          />
          <Button testID="open-add" label="添加规则" expanded={panel() === "add"} onPress={() => flip("add")} />
        </View>
        <If when={panel() === "add"}>
          <AddForm />
        </If>
        <If when={panel() === "lookup"}>
          <Lookup />
        </If>
        <Problem text={rulesProblem()} />
        <If when={done()}>
          {(change) => (
            <Notice text={change().text}>
              <If when={change().removed}>
                {(key) => <Button testID="undo-remove" label="撤销" onPress={() => undoRemove(key())} />}
              </If>
            </Notice>
          )}
        </If>
      </View>
      <List
        class="flex-1"
        each={shown()}
        estimatedItemSize={40}
        keyExtractor={(r: Rule) => r.key}
        empty={<Empty text={search().trim() ? `没有符合「${search().trim()}」的规则` : "还没有规则"} />}
      >
        {(rule: () => Rule) => (
          <If when={editing()?.key === rule().key} else={<RuleRow of={rule()} />}>
            <EditRow />
          </If>
        )}
      </List>
    </View>
  );
}

/** What a rule matches: the kind, and the value. */
function ConditionFields(props: {
  kind: Kind;
  value: string;
  onChange: (e: { kind: Kind; value: string }) => void;
  onSubmit: () => void;
}) {
  return (
    <>
      <Choices
        accessibilityLabel="匹配方式"
        of={KINDS}
        value={props.kind}
        onChange={({ value }) => props.onChange({ kind: value, value: props.value })}
      />
      <TextField
        testID="rule-value"
        class="flex-1"
        accessibilityLabel="规则内容"
        autoFocus
        placeholder={KINDS.find((k) => k.value === props.kind)?.hint}
        value={props.value}
        onChange={({ value }) => props.onChange({ kind: props.kind, value })}
        onSubmit={props.onSubmit}
      />
    </>
  );
}

function AddForm() {
  const add = async () => {
    const { kind, value, target } = added();
    if (await addRule(kind, value, target)) added.set({ ...added(), value: "" });
  };
  const choices = () =>
    targets().map((t) => ({
      label: targetName(t),
      checked: t === added().target,
      onSelect: () => added.set({ ...added(), target: t }),
    }));
  return (
    <View class="flex-row items-center gap-2">
      <ConditionFields
        kind={added().kind}
        value={added().value}
        onChange={(e) => added.set({ ...added(), ...e })}
        onSubmit={add}
      />
      <Dropdown
        label={targetName(added().target)}
        accessibilityLabel={`走 ${targetName(added().target)}`}
        disabled={saving()}
        items={choices()}
      />
      <Button testID="add-rule" variant="primary" label="添加" busy={saving()} onPress={add} />
    </View>
  );
}

/** The row of the rule that changes, in its place in the list. */
function EditRow() {
  const save = async () => {
    const rule = editing();
    if (rule && (await editRule(rule.key, rule.kind, rule.value))) editing.set(null);
  };
  return (
    <View class="flex-row items-center gap-2 bg-muted px-4 py-1.5">
      <ConditionFields
        kind={editing()?.kind ?? "domain_suffix"}
        value={editing()?.value ?? ""}
        onChange={(e) => editing.update((rule) => rule && { ...rule, ...e })}
        onSubmit={save}
      />
      <Button testID="cancel-rule" label="取消" onPress={() => editing.set(null)} />
      <Button testID="save-rule" variant="primary" label="保存" busy={saving()} onPress={save} />
    </View>
  );
}

/** Asks the kernel where an address goes. */
function Lookup() {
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

function RuleRow(props: { of: Rule }) {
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
      {
        label: "修改条件",
        disabled: !simple,
        onSelect: () => simple && editing.set({ key, kind: simple.kind as Kind, value: simple.value }),
      },
      { type: "separator" },
      move("上移", at <= 0, others[at - 1]?.key),
      move("下移", at >= last, others[at + 2]?.key),
      move("移到最前", at <= 0, others[0]?.key),
      move("移到最后", at >= last),
      { type: "separator" },
      { label: "删除", destructive: true, onSelect: () => void removeRule(props.of) },
    ];
  };
  return (
    <View class="flex-row items-center gap-2 px-4 py-0.5 hover:bg-muted">
      <Text class="flex-1 truncate text-sm text-foreground" tooltip={props.of.condition}>
        {props.of.condition}
      </Text>
      <Dropdown
        label={targetName(props.of.target)}
        accessibilityLabel={`${props.of.condition} 走 ${targetName(props.of.target)}`}
        quiet
        disabled={saving()}
        items={choices()}
      />
      <Dropdown
        testID={`more-${props.of.condition}`}
        accessibilityLabel={`${props.of.condition} 的更多操作`}
        quiet
        disabled={saving() || isFinal()}
        items={actions()}
      />
    </View>
  );
}
