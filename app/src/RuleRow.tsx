// A rule in the list: its kind, what it matches, what the user wrote about it, and where it goes.
import { View } from "nsh";
import type { MenuItem } from "nsh/desktop";
import type { Rule } from "app-native";
import { count, dateTime, duration } from "./format";
import { startEditingRule, startNewGroup } from "./RuleEditors";
import {
  assignRule,
  isPaused,
  keepRule,
  moveRule,
  removeRule,
  ruleGroups,
  rules,
  saving,
  setTarget,
  targetName,
  targets,
} from "./rules";
import { Clipped } from "./ui/clipped";
import { Label } from "./ui/label";
import { ListRow } from "./ui/list";
import { Dropdown } from "./ui/menu";
import { Select } from "./ui/select";

export function RuleRow(props: { of: Rule }) {
  // The last rule takes everything left: it can go elsewhere, but not away.
  const isFinal = () => props.of.key === "final";
  /** A rule that does not count for now can still be changed. */
  const faint = () => (isPaused(props.of.group) ? "opacity-50" : "");
  const choices = () =>
    targets()
      .filter((t) => !isFinal() || t !== "REJECT")
      .map((t) => ({ value: t, label: targetName(t) }));
  return (
    <ListRow nested menu={saving() || isFinal() ? undefined : actions(props.of)}>
      <Label kind="note" class={`w-14 ${faint()}`}>
        {props.of.label}
      </Label>
      <Clipped class={`flex-1 ${faint()}`} text={props.of.value || "以上都没有命中的流量"} />
      <If when={props.of.note}>{(note) => <Clipped kind="note" class="flex-1" text={note()} />}</If>
      <If when={props.of.until}>
        {(until) => (
          <Clipped
            kind="note"
            class="tabular-nums"
            text={`剩 ${duration(until() - Date.now())}`}
            detail={`${dateTime(until())} 自动删除，恢复原来的规则。`}
          />
        )}
      </If>
      {/* Lanes of their own keep the notes in line. */}
      <View class="w-16 items-end">
        <If when={props.of.hits > 0}>
          <Clipped
            kind="note"
            class="tabular-nums"
            text={`${count(props.of.hits)} 次`}
            detail={`最近一次命中：${dateTime(props.of.lastHit ?? 0)}`}
          />
        </If>
      </View>
      <View class="w-28 items-end">
        <Select
          testID={`target-${props.of.value}`}
          accessibilityLabel={`${props.of.label} ${props.of.value} 的去向`}
          quiet
          disabled={saving()}
          of={choices()}
          value={props.of.target}
          other={targetName(props.of.target)}
          onChange={({ value }) => void setTarget(props.of.key, value)}
        />
      </View>
      <Dropdown
        testID={`more-${props.of.value}`}
        accessibilityLabel={`${props.of.label} ${props.of.value} 的更多操作`}
        disabled={saving() || isFinal()}
        items={actions(props.of)}
      />
    </ListRow>
  );
}

function actions(rule: Rule): MenuItem[] {
  // All but the last rule, whose place is fixed. Rules move among those of their group.
  const all = rules().filter((r) => r.key !== "final");
  const at = all.findIndex((r) => r.key === rule.key);
  const isBeside = (i: number) => all[i]?.group === rule.group;
  const others = ruleGroups().filter((g) => g.name !== rule.group);
  if (rule.until != null) {
    return [
      { label: "改为一直有效", onSelect: () => void keepRule(rule.key) },
      { type: "separator" },
      { label: "删除", destructive: true, onSelect: () => void removeRule(rule) },
    ];
  }
  return [
    { label: rule.simple ? "修改条件和备注…" : "修改备注…", onSelect: () => startEditingRule(rule) },
    {
      label: "移到分组",
      submenu: [
        ...others.map((g) => ({ label: g.name, onSelect: () => void assignRule(rule.key, g.name) })),
        ...(others.length ? [{ type: "separator" as const }] : []),
        { label: "新分组…", onSelect: () => startNewGroup(rule) },
      ],
    },
    { type: "separator" },
    { label: "上移", disabled: !isBeside(at - 1), onSelect: () => void moveRule(rule.key, all[at - 1]?.key ?? null) },
    { label: "下移", disabled: !isBeside(at + 1), onSelect: () => void moveRule(rule.key, all[at + 2]?.key ?? null) },
    { type: "separator" },
    { label: "删除", destructive: true, onSelect: () => void removeRule(rule) },
  ];
}
