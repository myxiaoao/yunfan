// The routing rules in their groups: find, add, change, move and remove them, and see which one an
// address meets.
import { computed, effect, View, windowSize } from "nsh";
import type { MenuItem } from "nsh/desktop";
import type { Rule } from "app-native";
import { DoneNotice } from "./DoneNotice";
import { dateTime } from "./format";
import { groupActions, GroupsPage } from "./GroupsPage";
import { counted, t } from "./i18n";
import { importing, importProblem, isShipped, lookAtShipped, report } from "./imports";
import { rulesView } from "./navigation";
import { PageBar } from "./PageBar";
import { ProgramsPage } from "./ProgramsPage";
import { EditGroupRow, EditRuleRow, isEdited, NewGroupRow, ruleId } from "./RuleEditors";
import { AddForm, Lookup, only, panel, search, type Panel } from "./RulePanels";
import { RuleRow } from "./RuleRow";
import { RuleSetsPage } from "./RuleSetsPage";
import { areRulesOff, ModeNotice, ViewTabs } from "./RulesTabs";
import {
  clearHits,
  collapse,
  collapsed,
  covered,
  done,
  hitsSince,
  isOff,
  isPaused,
  isRest,
  loadCovered,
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

const onlyIdle = () => only() === "idle";
const onlyCovered = () => only() === "covered";
/** The group whose rules alone show. */
const onlyGroup = () => {
  const now = only();
  return now && typeof now === "object" ? now.group : null;
};

/** The last rule only stands with the group before it. */
const text = (r: Rule) =>
  `${r.label} ${r.value} ${r.note} ${isRest(r) ? "" : r.group} ${targetName(r.target)} ${r.target}`;

/** The window's width that holds how the rules work beside their number. */
const ROOM_FOR_ORDER = 960;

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
  const isMeant = (r: Rule) => {
    if (onlyIdle()) return r.hits === 0;
    return onlyCovered() ? !!covered()?.has(r.key) : r.group === onlyGroup();
  };
  // Any change of the rules can cover one, or lay it open; more hits do not.
  const order = computed(() => JSON.stringify(rules().map((r) => [r.key, isOff(r)])));
  effect(() => {
    if (onlyCovered() && order()) void loadCovered();
  });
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
    if (wanted()) return t("rulesPage.noMatch", { text: search().trim() });
    if (onlyGroup() !== null) return t("rulesPage.noneInGroup", { name: onlyGroup()! });
    if (onlyCovered()) return covered() ? t("rulesPage.noneCovered") : t("rulesPage.checkingCovered");
    return onlyIdle() ? t("rulesPage.allHit") : t("rulesPage.none");
  };
  const flip = (next: Panel) => {
    glide();
    panel.set(panel() === next ? null : next);
  };
  const more = (): MenuItem[] => [
    {
      label: collapsed().length ? t("rulesPage.expandAll") : t("rulesPage.collapseAll"),
      disabled: !ruleGroups().length || !!only() || !!wanted(),
      onSelect: () => collapse(collapsed().length ? [] : runs().map((r) => r.name)),
    },
    { type: "separator" },
    { label: t("rulesPage.onlyUnused"), checked: onlyIdle(), onSelect: () => only.set(onlyIdle() ? null : "idle") },
    {
      label: t("rulesPage.onlyCovered"),
      checked: onlyCovered(),
      onSelect: () => only.set(onlyCovered() ? null : "covered"),
    },
    { type: "separator" },
    { label: t("rulesPage.restartCount"), onSelect: () => void askToClearHits() },
    { label: t("importRow.shippedMenu"), disabled: importing() !== null, onSelect: lookAtShipped },
  ];
  /** The dialog tells it once there is one. */
  const shippedProblem = () => (isShipped() && !report() ? importProblem() : "");
  return (
    <View class="flex-1">
      <PageBar
        title={t("page.rules")}
        about={
          saving()
            ? t("common.saving")
            : t("rulesPage.count", {
                rules: counted("short", count()),
                order: windowSize().width >= ROOM_FOR_ORDER ? t("rulesPage.order") : "",
              })
        }
        below={
          <>
            <ViewTabs />
            <SearchField
              value={search()}
              placeholder={t("rulesPage.search")}
              onChange={({ value }) => search.set(value)}
            />
          </>
        }
      >
        <Button
          testID="open-lookup"
          label={t("rulesPage.lookup")}
          expanded={panel() === "lookup"}
          onPress={() => flip("lookup")}
        />
        <Button
          testID="open-add"
          label={t("rulesPage.create")}
          expanded={panel() === "add"}
          onPress={() => flip("add")}
        />
        <Dropdown testID="rules-more" accessibilityLabel={t("rulesPage.more")} items={more()} />
      </PageBar>
      <Above when={panel() !== null || !!only() || areRulesOff() || rulesProblem() + shippedProblem() !== ""}>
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
            text={t("rulesPage.unusedSince", { time: dateTime(hitsSince()) })}
            detail={t("rulesPage.unusedDetail")}
          >
            <Button testID="show-all-rules" label={t("rulesPage.showAll")} onPress={() => only.set(null)} />
          </Notice>
        </If>
        <If when={onlyCovered()}>
          <Notice text={t("rulesPage.covered")} detail={t("rulesPage.coveredDetail")}>
            <Button testID="show-all-rules" label={t("rulesPage.showAll")} onPress={() => only.set(null)} />
          </Notice>
        </If>
        <If when={onlyGroup() !== null}>
          <Notice text={t("rulesPage.onlyGroup", { name: onlyGroup()! })}>
            <Button testID="show-all-rules" label={t("rulesPage.showAll")} onPress={() => only.set(null)} />
          </Notice>
        </If>
        <Problem text={rulesProblem()} />
        <Problem text={shippedProblem()} />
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
              <If when={item().rule}>
                {(rule) => <RuleItem of={rule()} still={wanted() !== "" || onlyIdle() || onlyCovered()} />}
              </If>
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
    title: t("rulesPage.askRestart"),
    description: t("rulesPage.askRestartDetail"),
    action: t("rulesPage.reset"),
  });
  if (goOn) await clearHits();
}

/** A rule, or in its place what changes it. `still` is one among those a search found, which has no place
 * to move to: its neighbours in the list are not those it is beside. */
function RuleItem(props: { of: Rule; still: boolean }) {
  const isEditedAs = (what: "rule" | "new-group") => isEdited(what, ruleId(props.of.key));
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
  const isResting = () => isPaused(name());
  const detail = () => ruleGroups().find((g) => g.name === name())?.detail ?? "";
  const flip = () =>
    collapse(collapsed().includes(name()) ? collapsed().filter((n) => n !== name()) : [...collapsed(), name()]);
  return (
    <If
      when={isEdited("group", name())}
      else={
        <ListTitle menu={name() && !saving() ? groupActions(props.of) : undefined}>
          <Disclosure testID={`rules-${name()}`} expanded={props.open} onPress={flip}>
            <Label kind="heading" tone={isResting() ? "muted" : undefined}>
              {name() || t("common.ungrouped")}
            </Label>
            <Clipped kind="note" class="flex-1" text={detail()} />
            <Label kind="note" class="tabular-nums">
              {summaryOf(props.of)}
            </Label>
          </Disclosure>
          <If when={isResting()}>
            <Button
              testID={`resume-${name()}`}
              size="sm"
              label={t("common.enable")}
              disabled={saving()}
              onPress={() => void setGroupOn(name(), true)}
            />
          </If>
          <If when={name()}>
            <Dropdown
              testID={`group-more-${name()}`}
              accessibilityLabel={t("rulesPage.moreFor", { name: name() })}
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
