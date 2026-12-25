// The lists the rules name: those the user writes, and those that are downloaded and how old they are.
import { signal, View } from "nsh";
import type { MenuItem } from "nsh/desktop";
import type { RuleSet } from "app-native";
import { dateTime } from "./format";
import { PageBar } from "./PageBar";
import {
  EditSetRow,
  EditSetUrlRow,
  isEdited,
  SetText,
  SetTextNote,
  startEditingSet,
  startEditingSetUrl,
} from "./RuleEditors";
import {
  addOwnRuleSet,
  addRuleSet,
  ALL_SETS,
  changingSets,
  removeRuleSet,
  ruleSets,
  ruleSetsProblem,
  updateRuleSet,
  updating,
} from "./rule-sets";
import { ViewTabs } from "./RulesTabs";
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
/** What the kernel sees nothing of in a set the user writes. */
const COMMENT = /^\s*($|#|;|\/\/)/;
/** More conditions than fit in the widest row. */
const MOST_SHOWN = 20;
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
        {(set: () => RuleSet) => (
          <If
            when={isEdited("set", set().name)}
            else={
              <If when={isEdited("set-url", set().name)} else={<SetRow of={set()} />}>
                <EditSetUrlRow />
              </If>
            }
          >
            <EditSetRow />
          </If>
        )}
      </List>
    </View>
  );
}

const SOURCES = [
  { value: false, label: "从网址下载", testID: "set-by-url" },
  { value: true, label: "自己填写", testID: "set-by-hand" },
];
const isAdding = signal(false);
/** What was typed stays while other pages show. */
const NOTHING = { name: "", url: "", text: "" };
const newSet = signal(NOTHING);
const byHand = signal(false);

function AddSet() {
  onEscape(() => isAdding.set(false));
  const add = async () => {
    const { name, url, text } = newSet();
    if (await (byHand() ? addOwnRuleSet(name, text) : addRuleSet(name, url))) newSet.set(NOTHING);
  };
  return (
    <View class="gap-2">
      <Tabs accessibilityLabel="添加方式" of={SOURCES} value={byHand()} onChange={({ value }) => byHand.set(value)} />
      <View class="flex-row items-start gap-2">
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
        <If
          when={byHand()}
          else={
            <TextField
              testID="set-url"
              class="flex-1"
              accessibilityLabel="规则集网址"
              placeholder="网址，可以留空"
              value={newSet().url}
              onChange={({ value }) => newSet.set({ ...newSet(), url: value })}
              onSubmit={add}
            />
          }
        >
          <View class="flex-1">
            <SetText value={newSet().text} onChange={(text) => newSet.set({ ...newSet(), text })} />
          </View>
        </If>
        <Button testID="add-set" variant="primary" label="添加" busy={changingSets()} onPress={add} />
      </View>
      <If
        when={byHand()}
        else={
          <Label kind="note">
            网址可以是 sing-box 规则集（.srs、.json），也可以是 Clash 和 Surge 的规则列表，会自动转换。留空时，按名称从
            MetaCubeX 的域名规则库下载。
          </Label>
        }
      >
        <SetTextNote />
      </If>
      <Label kind="note">添加后，在“添加规则”里选择它才会生效。</Label>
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
  /** The conditions of one the user writes. */
  const lines = () => props.of.text?.split("\n").filter((line) => !COMMENT.test(line));
  const about = () => {
    if (lines()) return `自定义，${lines()?.length} 条`;
    if (props.of.url == null) return "本地文件";
    if (isUpdating(props.of.name)) return "正在更新";
    return props.of.updated == null ? "等待第一次更新" : `更新于 ${dateTime(props.of.updated)}`;
  };
  const isBusy = () => changingSets() || (props.of.url != null && isUpdating(props.of.name));
  const edit = () => void startEditingSet(props.of.name, props.of.text ?? "");
  const actions = (): MenuItem[] => [
    props.of.text == null
      ? { label: "更新", disabled: props.of.url == null, onSelect: () => void updateRuleSet(props.of.name) }
      : { label: "编辑…", onSelect: edit },
    ...(props.of.url == null
      ? []
      : [{ label: "修改网址…", onSelect: () => void startEditingSetUrl(props.of.name, props.of.url ?? "") }]),
    { type: "separator" },
    { label: "删除…", destructive: true, onSelect: () => void remove(props.of.name) },
  ];
  return (
    <View>
      <ListRow divided menu={isBusy() ? undefined : actions()}>
        <Clipped class="w-48" text={props.of.name} />
        <Clipped kind="note" class="flex-1" text={props.of.url ?? lines()?.slice(0, MOST_SHOWN).join("、") ?? ""} />
        <Label kind="note" class="tabular-nums">
          {about()}
        </Label>
        <If when={props.of.text != null}>
          <Button
            testID={`edit-set-${props.of.name}`}
            variant="ghost"
            accessibilityLabel={`编辑 ${props.of.name}`}
            label="编辑…"
            disabled={isBusy()}
            onPress={edit}
          />
        </If>
        <Dropdown
          testID={`set-more-${props.of.name}`}
          accessibilityLabel={`${props.of.name} 的更多操作`}
          disabled={isBusy()}
          items={actions()}
        />
      </ListRow>
      <If when={props.of.error}>
        {(error) => (
          <View class="flex-row items-center gap-3 ps-4 pe-15 pb-2">
            <Label kind="note" tone="danger" class="flex-1">
              {`${props.of.updated == null ? "更新失败" : "更新失败，仍在使用之前的版本"}：${error()}`}
            </Label>
            <If when={props.of.url != null}>
              <Button
                testID={`retry-set-${props.of.name}`}
                size="sm"
                accessibilityLabel={`重试更新 ${props.of.name}`}
                label="重试"
                busy={isUpdating(props.of.name)}
                onPress={() => void updateRuleSet(props.of.name)}
              />
            </If>
          </View>
        )}
      </If>
    </View>
  );
}
