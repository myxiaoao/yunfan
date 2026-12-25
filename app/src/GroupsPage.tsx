// The groups of the rules in their order, to name, move, pause and remove them.
import { View } from "nsh";
import type { MenuItem } from "nsh/desktop";
import { DoneNotice } from "./DoneNotice";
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
import { Button } from "./ui/button";
import { Switch } from "./ui/choice";
import { Clipped } from "./ui/clipped";
import { confirm } from "./ui/dialog";
import { Label } from "./ui/label";
import { Above, Empty, Problem } from "./ui/layout";
import { List, MovableRow } from "./ui/list";
import { Dropdown } from "./ui/menu";

const detailOf = (name: string) => ruleGroups().find((g) => g.name === name)?.detail ?? "";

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

/** What tells a run from others, also from one of the same name. */
const keyOf = (run: Run) => run.rules[0]?.key ?? "";

/** What can be done with a group, wherever it shows. Rules in a row without one can only be moved. */
export function groupActions(run: Run): MenuItem[] {
  const { name } = run;
  const at = placeOf(keyOf(run));
  const last = allRuns().length - 1;
  const move = (to: number) => void moveRun(keyOf(run), to);
  const moves: MenuItem[] = [
    { label: "移到最前", disabled: at <= 0, onSelect: () => move(0) },
    { label: "上移", disabled: at <= 0, onSelect: () => move(at - 1) },
    { label: "下移", disabled: at >= last, onSelect: () => move(at + 1) },
    { label: "移到最后", disabled: at >= last, onSelect: () => move(last) },
  ];
  if (!name) return moves;
  return [
    { label: "修改名称和说明…", onSelect: () => startEditingGroup(name, detailOf(name)) },
    { label: "在这里添加规则…", onSelect: () => addTo(name) },
    { label: isPaused(name) ? "启用分组" : "停用分组", onSelect: () => void setGroupOn(name, isPaused(name)) },
    { type: "separator" },
    ...moves,
    { type: "separator" },
    { label: "删除分组和规则…", destructive: true, onSelect: () => void remove(name) },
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
      <PageBar>
        <ViewTabs />
        <Label kind="detail" class="flex-1 truncate px-1 tabular-nums">
          {saving() ? "正在保存" : `${ruleGroups().length} 个分组，排在前面的先匹配，可以拖动`}
        </Label>
        <Button testID="new-group" label="新分组…" onPress={addGroup} />
      </PageBar>
      <Above when={areRulesOff() || rulesProblem() !== ""}>
        <ModeNotice />
        <Problem text={rulesProblem()} />
      </Above>
      <List
        each={ruleGroups().length ? allRuns() : []}
        estimatedItemSize={40}
        keyExtractor={keyOf}
        empty={<Empty text="还没有分组。添加规则时可以新建，也可以在规则的“…”里把它移到新分组。" />}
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
      name={name() || "未分组"}
      still={saving()}
      menu={saving() ? undefined : groupActions(props.of)}
      onMove={props.onMove}
    >
      <Clipped
        kind="heading"
        tone={!name() || isPaused(name()) ? "muted" : undefined}
        class="w-48"
        text={name() || "未分组"}
      />
      <Clipped kind="note" class="flex-1" text={detailOf(name())} />
      <Label kind="note" class="tabular-nums">
        {summaryOf(props.of)}
      </Label>
      <If when={name()}>
        <Button
          testID={`see-${name()}`}
          variant="ghost"
          accessibilityLabel={`查看 ${name()} 的规则`}
          label="查看"
          onPress={() => seeGroup(name())}
        />
        <Button
          testID={`edit-${name()}`}
          variant="ghost"
          accessibilityLabel={`修改 ${name()}`}
          label="修改…"
          disabled={saving()}
          onPress={() => startEditingGroup(name(), detailOf(name()))}
        />
        <Switch
          testID={`on-${name()}`}
          accessibilityLabel={`启用 ${name()}`}
          checked={!isPaused(name())}
          disabled={saving()}
          onChange={({ checked }) => void setGroupOn(name(), checked)}
        />
      </If>
      <Dropdown
        testID={`group-more-${name()}`}
        accessibilityLabel={`${name() || "未分组"} 的更多操作`}
        disabled={saving()}
        items={groupActions(props.of)}
      />
    </MovableRow>
  );
}
