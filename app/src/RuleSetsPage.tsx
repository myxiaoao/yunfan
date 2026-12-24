// The lists the rules name: how old each is, and downloading them.
import { signal, View } from "nsh";
import type { MenuItem } from "nsh/desktop";
import type { RuleSet } from "app-native";
import { dateTime } from "./format";
import { PageBar } from "./PageBar";
import {
  addRuleSet,
  ALL_SETS,
  changingSets,
  removeRuleSet,
  ruleSets,
  ruleSetsProblem,
  updateRuleSet,
  updating,
} from "./rule-sets";
import { changing, setRuleSetMinutes, settings } from "./settings";
import { Button } from "./ui/button";
import { Tabs } from "./ui/choice";
import { Clipped } from "./ui/clipped";
import { confirm } from "./ui/dialog";
import { TextField } from "./ui/field";
import { onEscape } from "./ui/keys";
import { Label } from "./ui/label";
import { Above, Empty, Problem } from "./ui/layout";
import { List, ListRow } from "./ui/list";
import { Dropdown } from "./ui/menu";
import { glide } from "./ui/motion";
import { Select } from "./ui/select";
import { OpenForm } from "./ui/surface";

const INTERVALS: { value: number | null; label: string }[] = [
  { value: null, label: "手动更新" },
  { value: 1440, label: "每天更新" },
  { value: 10_080, label: "每周更新" },
];
const VIEWS = [
  { value: false, label: "规则", testID: "show-rules" },
  { value: true, label: "规则集", testID: "show-rule-sets" },
];

/** Whether the page shows the rule sets rather than the rules. */
export const showSets = signal(false);

export function ViewTabs() {
  return (
    <Tabs accessibilityLabel="规则页内容" of={VIEWS} value={showSets()} onChange={({ value }) => showSets.set(value)} />
  );
}

const isUpdating = (name: string) => updating().includes(ALL_SETS) || updating().includes(name);

export function RuleSetsPage() {
  return (
    <View class="flex-1">
      <PageBar>
        <ViewTabs />
        <Label kind="detail" class="flex-1 truncate px-1 tabular-nums">
          {`${ruleSets().length} 个规则集`}
        </Label>
        <Select
          testID="sets-interval"
          accessibilityLabel="规则集的更新间隔"
          disabled={changing()}
          of={INTERVALS}
          value={settings().ruleSetMinutes ?? null}
          other="定时更新"
          onChange={({ value }) => void setRuleSetMinutes(value)}
        />
        <Button
          testID="update-all-sets"
          label="全部更新"
          busy={isUpdating(ALL_SETS)}
          onPress={() => updateRuleSet(ALL_SETS)}
        />
        <Button
          testID="open-add-set"
          label="添加规则集…"
          expanded={isAdding()}
          onPress={() => {
            glide();
            isAdding.set(!isAdding());
          }}
        />
      </PageBar>
      <Above when={isAdding() || ruleSetsProblem() !== ""}>
        <If when={isAdding()}>
          <OpenForm>
            <AddSet />
          </OpenForm>
        </If>
        <Problem text={ruleSetsProblem()} />
      </Above>
      <List
        each={ruleSets()}
        estimatedItemSize={40}
        keyExtractor={(set: RuleSet) => set.name}
        empty={<Empty text="还没有规则集" />}
      >
        {(set: () => RuleSet) => <SetRow of={set()} />}
      </List>
    </View>
  );
}

const isAdding = signal(false);
/** What was typed stays while other pages show. */
const newSet = signal({ name: "", url: "" });

function AddSet() {
  onEscape(() => isAdding.set(false));
  const add = async () => {
    if (await addRuleSet(newSet().name, newSet().url)) newSet.set({ name: "", url: "" });
  };
  return (
    <View class="gap-1">
      <View class="flex-row items-center gap-2">
        <TextField
          testID="set-name"
          class="w-48"
          accessibilityLabel="规则集名称"
          placeholder="名称，例如 spotify"
          autoFocus
          value={newSet().name}
          onChange={({ value }) => newSet.set({ ...newSet(), name: value })}
          onSubmit={add}
        />
        <TextField
          testID="set-url"
          class="flex-1"
          accessibilityLabel="规则集网址"
          placeholder="网址，可以留空"
          value={newSet().url}
          onChange={({ value }) => newSet.set({ ...newSet(), url: value })}
          onSubmit={add}
        />
        <Button testID="add-set" variant="primary" label="添加" busy={changingSets()} onPress={add} />
      </View>
      <Label kind="note" class="px-1">
        网址留空时，按名称从 MetaCubeX 的域名规则库下载。添加后，在“添加规则”里选择它才会生效。
      </Label>
    </View>
  );
}

async function remove(name: string) {
  const goOn = await confirm({
    title: `删除规则集「${name}」？`,
    description: "之后可以重新添加，或在设置的“备份”中恢复。",
    action: "删除",
  });
  if (goOn) await removeRuleSet(name);
}

function SetRow(props: { of: RuleSet }) {
  const age = () => {
    if (isUpdating(props.of.name)) return "正在更新";
    if (props.of.url == null) return "写在规则里，不需要更新";
    return props.of.updated == null ? "等待第一次更新" : `更新于 ${dateTime(props.of.updated)}`;
  };
  const isBusy = () => changingSets() || isUpdating(props.of.name);
  const actions = (): MenuItem[] => [
    { label: "更新", disabled: props.of.url == null, onSelect: () => void updateRuleSet(props.of.name) },
    { type: "separator" },
    { label: "删除…", destructive: true, onSelect: () => void remove(props.of.name) },
  ];
  return (
    <View>
      <ListRow divided menu={isBusy() ? undefined : actions()}>
        <Clipped class="w-48" text={props.of.name} />
        <Clipped kind="note" class="flex-1" text={props.of.url ?? ""} />
        <Label kind="note" class="tabular-nums">
          {age()}
        </Label>
        <Dropdown
          testID={`set-more-${props.of.name}`}
          accessibilityLabel={`${props.of.name} 的更多操作`}
          disabled={isBusy()}
          items={actions()}
        />
      </ListRow>
      <If when={props.of.error}>
        {(error) => (
          <Label kind="note" tone="danger" class="px-4 pb-1">
            {`${props.of.updated == null ? "更新失败" : "更新失败，仍在使用之前的版本"}：${error()}`}
          </Label>
        )}
      </If>
    </View>
  );
}
