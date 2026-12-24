// The routing rules in their groups: find, add, change, move and remove them, and see which one an
// address meets.
import { List, signal, Text, View, windowSize } from "nsh";
import type { MenuItem } from "nsh/desktop";
import type { Rule } from "app-native";
import { EditGroupRow, EditRuleRow, isEdited, NewGroupRow, startEditingGroup } from "./RuleEditors";
import { AddForm, addTo, Lookup, panel, type Panel } from "./RulePanels";
import { RuleRow } from "./RuleRow";
import { RuleSetsPage, showSets, ViewTabs } from "./RuleSetsPage";
import {
  collapse,
  collapsed,
  done,
  ruleGroups,
  rules,
  rulesProblem,
  saving,
  shiftGroup,
  targetName,
  undoRemove,
} from "./rules";
import { Button, Disclosure } from "./ui/button";
import { Clipped } from "./ui/clipped";
import { SearchField } from "./ui/field";
import { Icon } from "./ui/icon";
import { Empty, Problem } from "./ui/layout";
import { Dropdown } from "./ui/menu";
import { Notice } from "./ui/notice";

/** Rules in a row that are in one group. */
interface Run {
  name: string;
  rules: Rule[];
}

type Item = { run: Run; rule?: undefined } | { rule: Rule; run?: undefined };

/** Kept while other pages show. */
const search = signal("");

function runsOf(list: Rule[]): Run[] {
  const runs: Run[] = [];
  for (const rule of list) {
    const last = runs.at(-1);
    if (last && last.name === rule.group) last.rules.push(rule);
    else runs.push({ name: rule.group, rules: [rule] });
  }
  return runs;
}

const text = (r: Rule) =>
  `${r.label} ${r.value} ${r.note} ${r.group} ${targetName(r.target)} ${r.target}`.toLowerCase();

/** The window's width that holds how the rules work beside their number. */
const ROOM_FOR_ORDER = 960;

export function RulesPage() {
  return (
    <If when={showSets()} else={<RuleList />}>
      <RuleSetsPage />
    </If>
  );
}

function RuleList() {
  const wanted = () => search().trim().toLowerCase();
  const runs = () => runsOf(rules().filter((r) => text(r).includes(wanted())));
  /** Whether a run shows its rules: a search shows what it found. */
  const isOpen = (run: Run) => wanted() !== "" || !collapsed().includes(run.name);
  const items = (): Item[] => {
    // Without any group, titles would only repeat that there is none.
    if (!ruleGroups().length) return runs().flatMap((run) => run.rules.map((rule) => ({ rule })));
    return runs().flatMap((run): Item[] => [{ run }, ...(isOpen(run) ? run.rules.map((rule) => ({ rule })) : [])]);
  };
  const titles = () => items().flatMap((item, i) => (item.run ? [i] : []));
  const count = () => runs().reduce((sum, run) => sum + run.rules.length, 0);
  const flip = (next: Panel) => panel.set(panel() === next ? null : next);
  const flipAll = () => collapse(collapsed().length ? [] : runs().map((r) => r.name));
  return (
    <View class="flex-1 gap-3">
      <View class="gap-3 px-4">
        <View class="flex-row items-center gap-2">
          <ViewTabs />
          <SearchField
            value={search()}
            placeholder="搜索规则、备注或分组"
            onChange={({ value }) => search.set(value)}
          />
          <Text class="px-1 text-sm text-muted-foreground tabular-nums">
            {saving() ? "保存中…" : `${count()} 条${windowSize().width >= ROOM_FOR_ORDER ? "，从上往下匹配" : ""}`}
          </Text>
          <If when={ruleGroups().length > 0 && !wanted()}>
            <Button testID="flip-all" label={collapsed().length ? "全部展开" : "全部收起"} onPress={flipAll} />
          </If>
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
        each={items()}
        estimatedItemSize={36}
        keyExtractor={(item: Item) => item.rule?.key ?? `group ${item.run?.rules[0]?.key}`}
        stickyHeaderIndices={titles()}
        empty={<Empty text={wanted() ? `没有符合「${search().trim()}」的规则` : "还没有规则"} />}
      >
        {(item: () => Item) => (
          <If when={item().run} else={<If when={item().rule}>{(rule) => <RuleItem of={rule()} />}</If>}>
            {(run) => <GroupTitle of={run()} open={isOpen(run())} />}
          </If>
        )}
      </List>
    </View>
  );
}

/** A rule, or in its place what changes it. */
function RuleItem(props: { of: Rule }) {
  const isEditedAs = (what: "rule" | "new-group") => isEdited(what, props.of.key);
  return (
    <If
      when={isEditedAs("rule")}
      else={
        <If when={isEditedAs("new-group")} else={<RuleRow of={props.of} />}>
          <NewGroupRow />
        </If>
      }
    >
      <EditRuleRow />
    </If>
  );
}

function GroupTitle(props: { of: Run; open: boolean }) {
  const name = () => props.of.name;
  const detail = () => ruleGroups().find((g) => g.name === name())?.detail ?? "";
  const flip = () =>
    collapse(collapsed().includes(name()) ? collapsed().filter((n) => n !== name()) : [...collapsed(), name()]);
  /** `5 条 · 全部拦截`, or how many there are when they go to different places. */
  const summary = () => {
    const { rules } = props.of;
    const count = `${rules.length} 条`;
    const ways = new Set(rules.map((r) => r.target));
    if (ways.size !== 1) return count;
    return `${count} · ${rules.length > 1 ? "全部" : ""}${targetName(rules[0]!.target)}`;
  };
  const actions = (): MenuItem[] => {
    const at = ruleGroups().findIndex((g) => g.name === name());
    return [
      { label: "修改名称和说明", onSelect: () => startEditingGroup(name(), detail()) },
      { label: "在这里添加规则", onSelect: () => addTo(name()) },
      { type: "separator" },
      { label: "上移分组", disabled: at <= 0, onSelect: () => void shiftGroup(name(), true) },
      {
        label: "下移分组",
        disabled: at >= ruleGroups().length - 1,
        onSelect: () => void shiftGroup(name(), false),
      },
    ];
  };
  return (
    <If
      when={isEdited("group", name())}
      else={
        <View class="flex-row items-center gap-2 border-t border-border bg-background px-3 py-1">
          <Disclosure testID={`rules-${name()}`} expanded={props.open} onPress={flip}>
            <Icon name={props.open ? "chevronDown" : "chevronRight"} />
            <Text class="text-sm font-medium text-foreground">{name() || "未分组"}</Text>
            <Clipped class="flex-1 text-xs text-muted-foreground" text={detail()} />
            <Text class="text-xs text-muted-foreground tabular-nums">{summary()}</Text>
          </Disclosure>
          <If when={name()}>
            <Dropdown
              testID={`group-more-${name()}`}
              accessibilityLabel={`${name()} 的更多操作`}
              quiet
              disabled={saving()}
              items={actions()}
            />
          </If>
        </View>
      }
    >
      <EditGroupRow />
    </If>
  );
}
