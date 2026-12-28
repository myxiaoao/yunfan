// The groups of the rules in their order, to name, move, pause and remove them.
import { View } from "nsh";
import type { MenuItem } from "nsh/desktop";
import { DoneNotice } from "./DoneNotice";
import { counted, t } from "./i18n";
import { PageBar } from "./PageBar";
import { EditGroupRow, isEdited, startEditingGroup } from "./RuleEditors";
import { addGroup, addTo, seeGroup } from "./RulePanels";
import { ModeNotice, areRulesOff, ViewTabs } from "./RulesTabs";
import {
  allRuns,
  isPaused,
  isRest,
  moveRun,
  placeOf,
  removeGroup,
  ruleGroups,
  rules,
  rulesProblem,
  saving,
  setGroupOn,
  summaryOf,
  type Run,
} from "./rules";
import { hasRoom } from "./side";
import { Button } from "./ui/button";
import { Switch } from "./ui/choice";
import { Clipped } from "./ui/clipped";
import { confirm } from "./ui/dialog";
import { Baseline, Label } from "./ui/label";
import { Above, Empty, Problem } from "./ui/layout";
import { List, MovableRow } from "./ui/list";
import { Dropdown } from "./ui/menu";

const detailOf = (name: string) => ruleGroups().find((g) => g.name === name)?.detail ?? "";

async function remove(name: string) {
  // All of it goes, also what a search leaves out of sight.
  const count = rules().filter((r) => r.group === name && !isRest(r)).length;
  const goOn = await confirm({
    title: t("groupsPage.askRemove", { name, rules: counted("rule", count) }),
    description: t("groupsPage.askRemoveDetail"),
    action: t("common.delete"),
  });
  if (goOn) await removeGroup(name);
}

/** What tells a run from others, also from one of the same name. */
const keyOf = (run: Run) => run.rules[0]?.key ?? "";

/** What can be done with a group, wherever it shows. Rules in a row without one can only be moved. */
export function groupActions(run: Run): MenuItem[] {
  const { name } = run;
  const at = placeOf(keyOf(run));
  const last = allRuns().length - 1;
  const move = (to: number) => void moveRun(keyOf(run), to);
  const moves: MenuItem[] = [
    { label: t("groupsPage.toTop"), disabled: at <= 0, onSelect: () => move(0) },
    { label: t("common.moveUp"), disabled: at <= 0, onSelect: () => move(at - 1) },
    { label: t("common.moveDown"), disabled: at >= last, onSelect: () => move(at + 1) },
    { label: t("groupsPage.toBottom"), disabled: at >= last, onSelect: () => move(last) },
  ];
  if (!name) return moves;
  return [
    { label: t("groupsPage.rename"), onSelect: () => startEditingGroup(name, detailOf(name)) },
    { label: t("groupsPage.addRule"), onSelect: () => addTo(name) },
    {
      label: isPaused(name) ? t("groupsPage.enable") : t("groupsPage.disable"),
      onSelect: () => void setGroupOn(name, isPaused(name)),
    },
    { type: "separator" },
    ...moves,
    { type: "separator" },
    { label: t("groupsPage.remove"), destructive: true, onSelect: () => void remove(name) },
  ];
}

export function GroupsPage() {
  /** The run of the rule `key` was let go beside the one at `index`. */
  const drop = (key: string, index: number, isAfter: boolean) => {
    const from = placeOf(key);
    const beside = index + (isAfter ? 1 : 0);
    // Without it, what comes after moves up by one.
    const to = from < beside ? beside - 1 : beside;
    if (from >= 0 && to !== from) void moveRun(key, to);
  };
  return (
    <View class="flex-1">
      <PageBar
        title={t("page.rules")}
        about={
          saving() ? t("common.saving") : t("groupsPage.summary", { groups: counted("ruleGroup", ruleGroups().length) })
        }
        below={<ViewTabs />}
      >
        <Button testID="new-group" label={t("groupsPage.create")} onPress={addGroup} />
      </PageBar>
      <Above when={areRulesOff() || rulesProblem() !== ""}>
        <ModeNotice />
        <Problem text={rulesProblem()} />
      </Above>
      <List
        each={ruleGroups().length ? allRuns() : []}
        estimatedItemSize={40}
        keyExtractor={keyOf}
        empty={<Empty text={t("groupsPage.none")} />}
      >
        {(run: () => Run, index: () => number) => (
          <If
            when={isEdited("group", run().name)}
            else={<GroupRow of={run()} onMove={(key, isAfter) => drop(key, index(), isAfter)} />}
          >
            <EditGroupRow />
          </If>
        )}
      </List>
      <DoneNotice />
    </View>
  );
}

function GroupRow(props: { of: Run; onMove: (key: string, isAfter: boolean) => void }) {
  const name = () => props.of.name;
  return (
    <MovableRow
      id={keyOf(props.of)}
      testID={`row-${keyOf(props.of)}`}
      name={name() || t("common.ungrouped")}
      still={saving()}
      menu={saving() ? undefined : groupActions(props.of)}
      onMove={props.onMove}
    >
      <Baseline>
        <Clipped
          kind="heading"
          tone={!name() || isPaused(name()) ? "muted" : undefined}
          // The note beside it needs the room more.
          class={hasRoom() ? "w-48" : "w-28"}
          text={name() || t("common.ungrouped")}
        />
        <Clipped kind="note" class="flex-1" text={detailOf(name())} />
        <Label kind="note" class="tabular-nums">
          {summaryOf(props.of)}
        </Label>
      </Baseline>
      <If when={name()}>
        <Button
          testID={`see-${name()}`}
          variant="ghost"
          accessibilityLabel={t("groupsPage.viewOf", { name: name() })}
          label={t("groupsPage.view")}
          onPress={() => seeGroup(name())}
        />
        <Button
          testID={`edit-${name()}`}
          variant="ghost"
          accessibilityLabel={t("groupsPage.editOf", { name: name() })}
          label={t("common.edit")}
          disabled={saving()}
          onPress={() => startEditingGroup(name(), detailOf(name()))}
        />
        <Switch
          testID={`on-${name()}`}
          accessibilityLabel={t("groupsPage.enableOf", { name: name() })}
          checked={!isPaused(name())}
          disabled={saving()}
          onChange={({ checked }) => void setGroupOn(name(), checked)}
        />
      </If>
      <Dropdown
        testID={`group-more-${name()}`}
        accessibilityLabel={t("groupsPage.moreFor", { name: name() || t("common.ungrouped") })}
        disabled={saving()}
        items={groupActions(props.of)}
      />
    </MovableRow>
  );
}
