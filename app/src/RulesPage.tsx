// The routing rules in their groups: find, add, change, move and remove them, and see which one an
// address meets.
import { signal, View, windowSize } from "nsh";
import type { MenuItem } from "nsh/desktop";
import type { Rule } from "app-native";
import { DoneNotice } from "./DoneNotice";
import { dateTime } from "./format";
import { rulesView } from "./navigation";
import { PageBar } from "./PageBar";
import { ProgramsPage } from "./ProgramsPage";
import { EditGroupRow, EditRuleRow, isEdited, NewGroupRow, startEditingGroup } from "./RuleEditors";
import { AddForm, addTo, Lookup, panel, type Panel } from "./RulePanels";
import { RuleRow } from "./RuleRow";
import { RuleSetsPage } from "./RuleSetsPage";
import { areRulesOff, ModeNotice, ViewTabs } from "./RulesTabs";
import {
  clearHits,
  collapse,
  collapsed,
  done,
  hitsSince,
  isPaused,
  ruleGroups,
  rules,
  rulesProblem,
  saving,
  removeGroup,
  setGroupOn,
  shiftGroup,
  targetName,
} from "./rules";
import { matches } from "./search";
import { Button, Disclosure } from "./ui/button";
import { Clipped } from "./ui/clipped";
import { SearchField } from "./ui/field";
import { Label } from "./ui/label";
import { Above, Empty, Problem } from "./ui/layout";
import { List, ListTitle } from "./ui/list";
import { confirm } from "./ui/dialog";
import { Dropdown } from "./ui/menu";
import { glide } from "./ui/motion";
import { Notice } from "./ui/notice";
import { OpenForm } from "./ui/surface";

/** Rules in a row that are in one group. */
interface Run {
  name: string;
  rules: Rule[];
}

type Item = { run: Run; rule?: undefined } | { rule: Rule; run?: undefined };

/** Kept while other pages show. */
const search = signal("");
const onlyIdle = signal(false);

function runsOf(list: Rule[]): Run[] {
  const runs: Run[] = [];
  for (const rule of list) {
    const last = runs.at(-1);
    if (last && last.name === rule.group) last.rules.push(rule);
    else runs.push({ name: rule.group, rules: [rule] });
  }
  return runs;
}

/** Whether it is the rule that takes what no other did. */
const isRest = (r: Rule) => r.key === "final";
/** The last rule only stands with the group before it. */
const text = (r: Rule) =>
  `${r.label} ${r.value} ${r.note} ${isRest(r) ? "" : r.group} ${targetName(r.target)} ${r.target}`;

/** The window's width that holds how the rules work beside their number. */
const ROOM_FOR_ORDER = 1100;

export function RulesPage() {
  return (
    <>
      <If when={rulesView() === "rules"}>
        <RuleList />
      </If>
      <If when={rulesView() === "programs"}>
        <ProgramsPage />
      </If>
      <If when={rulesView() === "sets"}>
        <RuleSetsPage />
      </If>
    </>
  );
}

function RuleList() {
  const wanted = () => search().trim();
  // The last rule is not counted: no line of the kernel's log names it.
  const isShown = (r: Rule) => matches(text(r), search()) && (!onlyIdle() || (r.hits === 0 && !isRest(r)));
  const runs = () => runsOf(rules().filter((r) => !isRest(r) && isShown(r)));
  /** It takes what all groups leave, so it is in none of them. */
  const rest = () => rules().filter((r) => isRest(r) && isShown(r));
  /** Whether a run shows its rules: a search shows what it found. */
  const isOpen = (run: Run) => wanted() !== "" || onlyIdle() || !collapsed().includes(run.name);
  const items = (): Item[] => {
    // Without any group, titles would only repeat that there is none.
    const last = rest().map((rule) => ({ rule }));
    if (!ruleGroups().length) return [...runs().flatMap((run) => run.rules.map((rule) => ({ rule }))), ...last];
    const rows = (run: Run) => (isOpen(run) ? run.rules.map((rule) => ({ rule })) : []);
    return [...runs().flatMap((run): Item[] => [{ run }, ...rows(run)]), ...last];
  };
  const titles = () => items().flatMap((item, i) => (item.run ? [i] : []));
  const count = () => runs().reduce((sum, run) => sum + run.rules.length, rest().length);
  const nothing = () => {
    if (wanted()) return `没有符合「${search().trim()}」的规则`;
    return onlyIdle() ? "所有规则都命中过" : "还没有规则";
  };
  const flip = (next: Panel) => {
    glide();
    panel.set(panel() === next ? null : next);
  };
  const more = (): MenuItem[] => [
    {
      label: collapsed().length ? "全部展开" : "全部收起",
      disabled: !ruleGroups().length || onlyIdle() || !!wanted(),
      onSelect: () => collapse(collapsed().length ? [] : runs().map((r) => r.name)),
    },
    { type: "separator" },
    { label: "只看没命中过的规则", checked: onlyIdle(), onSelect: () => onlyIdle.set(!onlyIdle()) },
    { label: "重新开始统计命中…", onSelect: () => void askToClearHits() },
  ];
  return (
    <View class="flex-1">
      <PageBar>
        <ViewTabs />
        <SearchField value={search()} placeholder="搜索规则、备注或分组" onChange={({ value }) => search.set(value)} />
        <Label kind="detail" class="px-1 tabular-nums">
          {saving() ? "正在保存" : `${count()} 条${windowSize().width >= ROOM_FOR_ORDER ? "，从上往下匹配" : ""}`}
        </Label>
        <Button testID="open-lookup" label="查询走向…" expanded={panel() === "lookup"} onPress={() => flip("lookup")} />
        <Button testID="open-add" label="添加规则…" expanded={panel() === "add"} onPress={() => flip("add")} />
        <Dropdown testID="rules-more" accessibilityLabel="规则页的更多操作" items={more()} />
      </PageBar>
      <Above when={panel() !== null || onlyIdle() || areRulesOff() || rulesProblem() !== ""}>
        <ModeNotice />
        <If when={panel() === "add"}>
          <OpenForm>
            <AddForm />
          </OpenForm>
        </If>
        <If when={panel() === "lookup"}>
          <OpenForm>
            <Lookup />
          </OpenForm>
        </If>
        <If when={onlyIdle()}>
          <Notice
            text={`从 ${dateTime(hitsSince())} 起没有命中过的规则`}
            detail="统计时间短的话，平时少用的规则也会在这里，删除前先核对。"
          >
            <Button testID="show-all-rules" label="显示全部" onPress={() => onlyIdle.set(false)} />
          </Notice>
        </If>
        <Problem text={rulesProblem()} />
      </Above>
      <List
        titled
        // The last rows can be scrolled clear of the notice over them.
        contentClass={done()?.removed ? "pb-16" : ""}
        each={items()}
        estimatedItemSize={36}
        keyExtractor={(item: Item) => item.rule?.key ?? `group ${item.run?.rules[0]?.key}`}
        stickyHeaderIndices={titles()}
        empty={<Empty text={nothing()} onClear={wanted() ? () => search.set("") : undefined} />}
      >
        {(item: () => Item) => (
          <If
            when={item().run}
            else={
              <If when={item().rule}>{(rule) => <RuleItem of={rule()} still={wanted() !== "" || onlyIdle()} />}</If>
            }
          >
            {(run) => <GroupTitle of={run()} open={isOpen(run())} />}
          </If>
        )}
      </List>
      <DoneNotice />
    </View>
  );
}

async function askToClearHits() {
  const goOn = await confirm({
    title: "重新开始统计命中次数？",
    description: "现在的次数会清零，不能恢复。规则不受影响。",
    action: "清零",
  });
  if (goOn) await clearHits();
}

/** A rule, or in its place what changes it. `still` is one among those a search found, which has no place
 * to move to: its neighbours in the list are not those it is beside. */
function RuleItem(props: { of: Rule; still: boolean }) {
  const isEditedAs = (what: "rule" | "new-group") => isEdited(what, props.of.key);
  return (
    <If
      when={isEditedAs("rule")}
      else={
        <If when={isEditedAs("new-group")} else={<RuleRow of={props.of} still={props.still} />}>
          <NewGroupRow />
        </If>
      }
    >
      <EditRuleRow />
    </If>
  );
}

async function remove(name: string) {
  // All of it goes, also what a search leaves out of sight.
  const count = rules().filter((r) => r.group === name && !isRest(r)).length;
  const goOn = await confirm({
    title: `删除分组「${name}」和其中的 ${count} 条规则？`,
    description: "之后可以在设置的“备份”中恢复。",
    action: "删除",
  });
  if (goOn) await removeGroup(name);
}

function GroupTitle(props: { of: Run; open: boolean }) {
  const name = () => props.of.name;
  const isOff = () => isPaused(name());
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
      { label: "修改名称和说明…", onSelect: () => startEditingGroup(name(), detail()) },
      { label: "在这里添加规则…", onSelect: () => addTo(name()) },
      { label: isOff() ? "启用分组" : "停用分组", onSelect: () => void setGroupOn(name(), isOff()) },
      { type: "separator" },
      { label: "上移分组", disabled: at <= 0, onSelect: () => void shiftGroup(name(), true) },
      {
        label: "下移分组",
        disabled: at >= ruleGroups().length - 1,
        onSelect: () => void shiftGroup(name(), false),
      },
      { type: "separator" },
      { label: "删除分组和规则…", destructive: true, onSelect: () => void remove(name()) },
    ];
  };
  return (
    <If
      when={isEdited("group", name())}
      else={
        <ListTitle menu={name() && !saving() ? actions() : undefined}>
          <Disclosure testID={`rules-${name()}`} expanded={props.open} onPress={flip}>
            <Label kind="heading" tone={isOff() ? "muted" : undefined}>
              {name() || "未分组"}
            </Label>
            <Clipped kind="note" class="flex-1" text={detail()} />
            <Label kind="note" class="tabular-nums">
              {isOff() ? `已停用 · ${props.of.rules.length} 条` : summary()}
            </Label>
          </Disclosure>
          <If when={isOff()}>
            <Button
              testID={`resume-${name()}`}
              size="sm"
              label="启用"
              disabled={saving()}
              onPress={() => void setGroupOn(name(), true)}
            />
          </If>
          <If when={name()}>
            <Dropdown
              testID={`group-more-${name()}`}
              accessibilityLabel={`${name()} 的更多操作`}
              disabled={saving()}
              items={actions()}
            />
          </If>
        </ListTitle>
      }
    >
      <EditGroupRow />
    </If>
  );
}
