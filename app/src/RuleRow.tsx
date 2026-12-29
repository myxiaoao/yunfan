// A rule in the list: its kind, what it matches, what the user wrote about it, and where it goes.
import { View } from "nsh";
import type { MenuItem } from "nsh/desktop";
import type { Rule } from "app-native";
import { dateTime, duration, times } from "./format";
import { kindOfWay } from "./groups";
import { language, listed, t } from "./i18n";
import { startEditingRule, startNewGroup } from "./RuleEditors";
import { only } from "./RulePanels";
import {
  assignRule,
  covered,
  isOff,
  keepRule,
  moveRule,
  removeRule,
  ruleGroups,
  rules,
  saving,
  setRuleOn,
  setTarget,
  targetName,
  targets,
} from "./rules";
import { Clipped } from "./ui/clipped";
import { Baseline, Label } from "./ui/label";
import { ListRow } from "./ui/list";
import { Dropdown } from "./ui/menu";
import { Select } from "./ui/select";
import { WayMark } from "./ui/way";

export function RuleRow(props: { of: Rule; still?: boolean }) {
  // The last rule takes everything left: it can go elsewhere, but not away.
  const isFinal = () => props.of.key === "final";
  // A rule that does not count for now can still be changed, so it stays readable.
  const choices = () =>
    targets()
      .filter((t) => !isFinal() || t !== "REJECT")
      .map((t) => ({ value: t, label: targetName(t) }));
  return (
    <ListRow nested divided={isFinal()} menu={saving() || isFinal() ? undefined : actions(props.of, props.still)}>
      <Baseline>
        <Label kind="note" class={language() === "zh" ? "w-14" : "w-24"}>
          {props.of.label}
        </Label>
        <Clipped
          class="flex-1"
          tone={isOff(props.of) ? "muted" : undefined}
          text={props.of.value || (rules().length > 1 ? t("ruleRow.rest") : t("ruleRow.all"))}
        />
        <If
          when={only() === "covered" ? covered()?.get(props.of.key) : undefined}
          else={<If when={props.of.note}>{(note) => <Clipped kind="note" class="flex-1" text={note()} />}</If>}
        >
          {(by) => (
            <Clipped kind="note" tone="warning" class="flex-1" text={t("ruleRow.coveredBy", { rules: listed(by()) })} />
          )}
        </If>
        <If when={!props.of.on}>
          <Label kind="note">{t("ruleRow.off")}</Label>
        </If>
        <If when={props.of.until}>
          {(until) => (
            <Clipped
              kind="note"
              class="tabular-nums"
              text={t("ruleRow.left", { time: duration(until() - Date.now()) })}
              detail={t("ruleRow.until", { time: dateTime(until()) })}
            />
          )}
        </If>
        {/* Lanes of their own keep the notes in line. */}
        <View class="w-16 items-end">
          <If when={props.of.hits > 0}>
            <Clipped
              kind="note"
              class="tabular-nums"
              text={times(props.of.hits)}
              detail={t("ruleRow.lastHit", { time: dateTime(props.of.lastHit ?? 0) })}
            />
          </If>
        </View>
      </Baseline>
      <View class="w-32 flex-row items-center">
        <WayMark of={kindOfWay(props.of.target)} off={isOff(props.of)} />
        <Select
          testID={`target-${props.of.value}`}
          accessibilityLabel={t("ruleRow.routeOf", { label: props.of.label, value: props.of.value })}
          quiet
          muted={isOff(props.of)}
          disabled={saving()}
          of={choices()}
          value={props.of.target}
          other={targetName(props.of.target)}
          onChange={({ value }) => void setTarget(props.of.key, value)}
        />
      </View>
      <Dropdown
        testID={`more-${props.of.value}`}
        accessibilityLabel={t("ruleRow.moreFor", { label: props.of.label, value: props.of.value })}
        disabled={saving() || isFinal()}
        items={actions(props.of, props.still)}
      />
    </ListRow>
  );
}

function actions(rule: Rule, still = false): MenuItem[] {
  // All but the last rule, whose place is fixed. Rules move among those of their group.
  const all = rules().filter((r) => r.key !== "final");
  const at = all.findIndex((r) => r.key === rule.key);
  const isBeside = (i: number) => all[i]?.group === rule.group;
  // Rules of a group stand together, so its ends are where its neighbours change.
  let [first, last] = [at, at];
  while (isBeside(first - 1)) first--;
  while (isBeside(last + 1)) last++;
  const move = (before: number) => void moveRule(rule.key, all[before]?.key ?? null);
  const moves: MenuItem[] = [
    { label: t("ruleRow.toTop"), disabled: at === first, onSelect: () => move(first) },
    { label: t("common.moveUp"), disabled: at === first, onSelect: () => move(at - 1) },
    { label: t("common.moveDown"), disabled: at === last, onSelect: () => move(at + 2) },
    { label: t("ruleRow.toBottom"), disabled: at === last, onSelect: () => move(last + 1) },
    { type: "separator" },
  ];
  const others = ruleGroups().filter((g) => g.name !== rule.group);
  if (rule.until != null) {
    return [
      { label: t("ruleRow.keep"), onSelect: () => void keepRule(rule.key) },
      { type: "separator" },
      { label: t("common.delete"), destructive: true, onSelect: () => void removeRule(rule) },
    ];
  }
  return [
    { label: rule.simple ? t("ruleRow.edit") : t("ruleRow.editNote"), onSelect: () => startEditingRule(rule) },
    {
      label: t("ruleRow.moveTo"),
      submenu: [
        ...others.map((g) => ({ label: g.name, onSelect: () => void assignRule(rule.key, g.name) })),
        ...(others.length ? [{ type: "separator" as const }] : []),
        { label: t("ruleRow.newGroup"), onSelect: () => startNewGroup(rule) },
      ],
    },
    {
      label: rule.on ? t("common.disable") : t("common.enable"),
      onSelect: () => void setRuleOn(rule.key, !rule.on),
    },
    { type: "separator" },
    ...(still ? [] : moves),
    { label: t("common.delete"), destructive: true, onSelect: () => void removeRule(rule) },
  ];
}
