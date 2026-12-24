// The lists the rules name: how old each is, and downloading them.
import { List, signal, Text, View } from "nsh";
import type { RuleSet } from "app-native";
import { dateTime } from "./format";
import { ALL_SETS, ruleSets, ruleSetsProblem, updateRuleSet, updating } from "./rule-sets";
import { changing, setRuleSetMinutes, settings } from "./settings";
import { Button } from "./ui/button";
import { Choices, Tabs } from "./ui/choice";
import { Clipped } from "./ui/clipped";
import { Empty, Problem } from "./ui/layout";

const INTERVALS: { value: number | null; label: string; testID: string }[] = [
  { value: null, label: "手动更新", testID: "sets-by-hand" },
  { value: 1440, label: "每天", testID: "sets-daily" },
  { value: 10_080, label: "每周", testID: "sets-weekly" },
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
    <View class="flex-1 gap-3">
      <View class="gap-3 px-4">
        <View class="flex-row items-center gap-2">
          <ViewTabs />
          <Text class="flex-1 truncate px-1 text-sm text-muted-foreground tabular-nums">
            {`${ruleSets().length} 个规则集`}
          </Text>
          <Choices
            accessibilityLabel="规则集的更新间隔"
            of={INTERVALS}
            value={settings().ruleSetMinutes ?? null}
            onChange={({ value }) => !changing() && void setRuleSetMinutes(value)}
          />
          <Button
            testID="update-all-sets"
            label={isUpdating(ALL_SETS) ? "更新中…" : "全部更新"}
            busy={isUpdating(ALL_SETS)}
            onPress={() => updateRuleSet(ALL_SETS)}
          />
        </View>
        <Problem text={ruleSetsProblem()} />
      </View>
      <List
        class="flex-1"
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

function SetRow(props: { of: RuleSet }) {
  const age = () => {
    if (props.of.url == null) return "写在规则里，不需要更新";
    return props.of.updated == null ? "等待第一次更新" : `更新于 ${dateTime(props.of.updated)}`;
  };
  return (
    <View class="border-t border-border px-4 py-1">
      <View class="flex-row items-center gap-3">
        <Clipped class="w-48 text-sm text-foreground" text={props.of.name} />
        <Clipped class="flex-1 text-xs text-muted-foreground" text={props.of.url ?? ""} />
        <Text class="text-xs text-muted-foreground tabular-nums">{age()}</Text>
        <View class="w-18 items-end">
          <If when={props.of.url != null}>
            <Button
              testID={`update-set-${props.of.name}`}
              variant="ghost"
              size="sm"
              label={isUpdating(props.of.name) ? "更新中…" : "更新"}
              busy={isUpdating(props.of.name)}
              onPress={() => updateRuleSet(props.of.name)}
            />
          </If>
        </View>
      </View>
      <If when={props.of.error}>
        {(error) => (
          <Text class="pb-1 text-xs text-destructive">
            {`${props.of.updated == null ? "更新失败" : "更新失败，仍在使用之前的版本"}：${error()}`}
          </Text>
        )}
      </If>
    </View>
  );
}
