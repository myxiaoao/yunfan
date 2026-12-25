// The groups of the rules in their order, to name, move, pause and remove them.
import { View } from "nsh";
import type { MenuItem } from "nsh/desktop";
import { setRulesView } from "./navigation";
import { PageBar } from "./PageBar";
import { EditGroupRow, isEdited, startEditingGroup } from "./RuleEditors";
import { addGroup, addTo, search } from "./RulePanels";
import { ModeNotice, areRulesOff, ViewTabs } from "./RulesTabs";
import {
  allRuns,
  isPaused,
  isRest,
  moveGroup,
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

/** What can be done with a group, wherever it shows. */
export function groupActions(name: string): MenuItem[] {
  const at = allRuns().findIndex((r) => r.name === name);
  const last = allRuns().length - 1;
  const move = (to: number) => void moveGroup(name, to);
  return [
    { label: "修改名称和说明…", onSelect: () => startEditingGroup(name, detailOf(name)) },
    { label: "在这里添加规则…", onSelect: () => addTo(name) },
    { label: isPaused(name) ? "启用分组" : "停用分组", onSelect: () => void setGroupOn(name, isPaused(name)) },
    { type: "separator" },
    { label: "移到最前", disabled: at <= 0, onSelect: () => move(0) },
    { label: "上移", disabled: at <= 0, onSelect: () => move(at - 1) },
    { label: "下移", disabled: at >= last, onSelect: () => move(at + 1) },
    { label: "移到最后", disabled: at >= last, onSelect: () => move(last) },
    { type: "separator" },
    { label: "删除分组和规则…", destructive: true, onSelect: () => void remove(name) },
  ];
}

export function GroupsPage() {
  /** `id` was let go beside the run at `index`. */
  const drop = (id: string, index: number, isAfter: boolean) => {
    const from = allRuns().findIndex((r) => r.name === id);
    const beside = index + (isAfter ? 1 : 0);
    // Without it, what comes after moves up by one.
    const to = from < beside ? beside - 1 : beside;
    if (from >= 0 && to !== from) void moveGroup(id, to);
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
        keyExtractor={(run: Run) => `${run.name} ${run.rules[0]?.key}`}
        empty={<Empty text="还没有分组。添加规则时可以新建，也可以在规则的“…”里把它移到新分组。" />}
      >
        {(run: () => Run, index: () => number) => (
          <If
            when={isEdited("group", run().name)}
            else={<GroupRow of={run()} onMove={(id, isAfter) => drop(id, index(), isAfter)} />}
          >
            <EditGroupRow />
          </If>
        )}
      </List>
    </View>
  );
}

function GroupRow(props: { of: Run; onMove: (id: string, isAfter: boolean) => void }) {
  const name = () => props.of.name;
  const see = () => {
    search.set(name());
    setRulesView("rules");
  };
  return (
    <MovableRow
      id={name()}
      name={name()}
      still={!name() || saving()}
      menu={name() && !saving() ? groupActions(name()) : undefined}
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
      <If when={name()} else={<View class="min-h-8" />}>
        <Button
          testID={`see-${name()}`}
          variant="ghost"
          accessibilityLabel={`查看 ${name()} 的规则`}
          label="查看"
          onPress={see}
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
        <Dropdown
          testID={`group-more-${name()}`}
          accessibilityLabel={`${name()} 的更多操作`}
          disabled={saving()}
          items={groupActions(name())}
        />
      </If>
    </MovableRow>
  );
}
