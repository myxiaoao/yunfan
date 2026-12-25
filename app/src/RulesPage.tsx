// The routing rules in their groups: find, add, change, move and remove them, and see which one an
// address meets.
import { signal, View, windowSize } from "nsh";
import type { MenuItem } from "nsh/desktop";
import type { Rule } from "app-native";
import { DoneNotice } from "./DoneNotice";
import { dateTime } from "./format";
import { groupActions, GroupsPage } from "./GroupsPage";
import { rulesView } from "./navigation";
import { PageBar } from "./PageBar";
import { ProgramsPage } from "./ProgramsPage";
import { EditGroupRow, EditRuleRow, isEdited, NewGroupRow } from "./RuleEditors";
import { AddForm, Lookup, only, panel, type Panel } from "./RulePanels";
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
  isRest,
  ruleGroups,
  rules,
  rulesProblem,
  runsOf,
  saving,
  setGroupOn,
  summaryOf,
  targetName,
  type Run,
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

type Item = { run: Run; rule?: undefined } | { rule: Rule; run?: undefined };

/** Kept while other pages show. */
const search = signal("");
const onlyIdle = () => only() === "idle";
/** The group whose rules alone show. */
const onlyGroup = () => {
  const now = only();
  return now && now !== "idle" ? now.group : null;
};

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
      <If when={rulesView() === "groups"}>
        <GroupsPage />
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
  const isMeant = (r: Rule) => (onlyIdle() ? r.hits === 0 : onlyGroup() === null || r.group === onlyGroup());
  const isShown = (r: Rule) => matches(text(r), search()) && (!only() || (isMeant(r) && !isRest(r)));
  const runs = () => runsOf(rules().filter((r) => !isRest(r) && isShown(r)));
  /** It takes what all groups leave, so it is in none of them. */
  const rest = () => rules().filter((r) => isRest(r) && isShown(r));
  /** Whether a run shows its rules: a search shows what it found. */
  const isOpen = (run: Run) => wanted() !== "" || !!only() || !collapsed().includes(run.name);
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
    if (onlyGroup() !== null) return `分组「${onlyGroup()}」里没有规则`;
    return onlyIdle() ? "所有规则都命中过" : "还没有规则";
  };
  const flip = (next: Panel) => {
    glide();
    panel.set(panel() === next ? null : next);
  };
  const more = (): MenuItem[] => [
    {
      label: collapsed().length ? "全部展开" : "全部收起",
      disabled: !ruleGroups().length || !!only() || !!wanted(),
      onSelect: () => collapse(collapsed().length ? [] : runs().map((r) => r.name)),
    },
    { type: "separator" },
    { label: "只看没命中过的规则", checked: onlyIdle(), onSelect: () => only.set(onlyIdle() ? null : "idle") },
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
      <Above when={panel() !== null || !!only() || areRulesOff() || rulesProblem() !== ""}>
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
            <Button testID="show-all-rules" label="显示全部" onPress={() => only.set(null)} />
          </Notice>
        </If>
        <If when={onlyGroup() !== null}>
          <Notice text={`只显示分组「${onlyGroup()}」的规则`}>
            <Button testID="show-all-rules" label="显示全部" onPress={() => only.set(null)} />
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

function GroupTitle(props: { of: Run; open: boolean }) {
  const name = () => props.of.name;
  const isOff = () => isPaused(name());
  const detail = () => ruleGroups().find((g) => g.name === name())?.detail ?? "";
  const flip = () =>
    collapse(collapsed().includes(name()) ? collapsed().filter((n) => n !== name()) : [...collapsed(), name()]);
  return (
    <If
      when={isEdited("group", name())}
      else={
        <ListTitle menu={name() && !saving() ? groupActions(props.of) : undefined}>
          <Disclosure testID={`rules-${name()}`} expanded={props.open} onPress={flip}>
            <Label kind="heading" tone={isOff() ? "muted" : undefined}>
              {name() || "未分组"}
            </Label>
            <Clipped kind="note" class="flex-1" text={detail()} />
            <Label kind="note" class="tabular-nums">
              {summaryOf(props.of)}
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
              items={groupActions(props.of)}
            />
          </If>
        </ListTitle>
      }
    >
      <EditGroupRow />
    </If>
  );
}
