// The lists the rules name: those the user writes, and those that are downloaded and how old they are.
import { signal, View } from "nsh";
import type { MenuItem } from "nsh/desktop";
import type { RuleSet } from "app-native";
import { recent } from "./format";
import { remember } from "./drafts";
import { counted, listed, t } from "./i18n";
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
import { ProblemOf } from "./SettingRow";
import { changing, setRuleSetMinutes, settings, settingsProblem } from "./settings";
import { Button } from "./ui/button";
import { Tabs } from "./ui/choice";
import { Clipped } from "./ui/clipped";
import { confirm } from "./ui/dialog";
import { TextField } from "./ui/field";
import { onEscape } from "./ui/keys";
import { Baseline, Label } from "./ui/label";
import { Above, Empty, Problem } from "./ui/layout";
import { List, ListRow } from "./ui/list";
import { Dropdown } from "./ui/menu";
import { glide } from "./ui/motion";
import { Select } from "./ui/select";
import { OpenForm } from "./ui/surface";

const INTERVALS: { value: number | null; label: string }[] = [
  {
    value: null,
    get label() {
      return t("ruleSetsPage.byHand");
    },
  },
  {
    value: 1440,
    get label() {
      return t("ruleSetsPage.daily");
    },
  },
  {
    value: 10_080,
    get label() {
      return t("ruleSetsPage.weekly");
    },
  },
];
/** What the kernel sees nothing of in a set the user writes. */
const COMMENT = /^\s*($|#|;|\/\/)/;
/** More conditions than fit in the widest row. */
const MOST_SHOWN = 20;
const isUpdating = (name: string) => updating().includes(ALL_SETS) || updating().includes(name);

export function RuleSetsPage() {
  return (
    <View class="flex-1">
      <PageBar title={t("page.rules")} about={counted("ruleSet", ruleSets().length)} below={<ViewTabs />}>
        <Select
          testID="sets-interval"
          accessibilityLabel={t("ruleSetsPage.interval")}
          disabled={changing()}
          of={INTERVALS}
          value={settings().ruleSetMinutes ?? null}
          other={t("ruleSetsPage.scheduled")}
          onChange={({ value }) => void setRuleSetMinutes(value)}
        />
        <Button
          testID="update-all-sets"
          label={t("ruleSetsPage.updateAll")}
          busy={isUpdating(ALL_SETS)}
          onPress={() => updateRuleSet(ALL_SETS)}
        />
        <Button
          testID="open-add-set"
          label={t("ruleSetsPage.create")}
          expanded={isAdding()}
          onPress={() => {
            glide();
            isAdding.set(!isAdding());
          }}
        />
      </PageBar>
      <Above when={isAdding() || ruleSetsProblem() !== "" || settingsProblem()?.of === "rule-sets"}>
        <If when={isAdding()}>
          <OpenForm>
            <AddSet />
          </OpenForm>
        </If>
        <Problem text={ruleSetsProblem()} />
        <ProblemOf subject="rule-sets" />
      </Above>
      <List
        each={ruleSets()}
        estimatedItemSize={40}
        keyExtractor={(set: RuleSet) => set.name}
        empty={<Empty text={t("ruleSetsPage.none")} />}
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
  {
    value: false,
    get label() {
      return t("ruleSetsPage.download");
    },
    testID: "set-by-url",
  },
  {
    value: true,
    get label() {
      return t("ruleSetsPage.own");
    },
    testID: "set-by-hand",
  },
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
    const isSame = remember(newSet);
    const isAdded = await (byHand() ? addOwnRuleSet(name, text) : addRuleSet(name, url));
    // While it downloads the user may go on with the next one.
    if (isAdded && isSame()) newSet.set(NOTHING);
  };
  return (
    <View class="gap-2">
      <Tabs
        accessibilityLabel={t("ruleSetsPage.how")}
        of={SOURCES}
        value={byHand()}
        onChange={({ value }) => byHand.set(value)}
      />
      <View class="flex-row items-start gap-2">
        <TextField
          testID="set-name"
          class="w-48"
          accessibilityLabel={t("ruleSetsPage.name")}
          placeholder={t("ruleSetsPage.namePlaceholder")}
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
              accessibilityLabel={t("ruleSetsPage.address")}
              placeholder={t("ruleSetsPage.addressPlaceholder")}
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
        <Button testID="add-set" variant="primary" label={t("common.add")} busy={changingSets()} onPress={add} />
      </View>
      <If when={byHand()} else={<Label kind="note">{t("ruleSetsPage.addressDetail")}</Label>}>
        <SetTextNote />
      </If>
      <Label kind="note">{t("ruleSetsPage.useDetail")}</Label>
    </View>
  );
}

async function remove(name: string) {
  const goOn = await confirm({
    title: t("ruleSetsPage.askRemove", { name }),
    description: t("ruleSetsPage.askRemoveDetail"),
    action: t("common.delete"),
  });
  if (goOn) await removeRuleSet(name);
}

function SetRow(props: { of: RuleSet }) {
  /** The conditions of one the user writes. */
  const lines = () => props.of.text?.split("\n").filter((line) => !COMMENT.test(line));
  const about = () => {
    if (lines()) return t("ruleSetsPage.lines", { lines: counted("entry", lines()!.length) });
    if (props.of.url == null) return t("ruleSetsPage.local");
    if (isUpdating(props.of.name)) return t("ruleSetsPage.updating");
    return props.of.updated == null
      ? t("ruleSetsPage.waiting")
      : t("ruleSetsPage.updated", { time: recent(props.of.updated) });
  };
  const isBusy = () => changingSets() || (props.of.url != null && isUpdating(props.of.name));
  const edit = () => void startEditingSet(props.of.name, props.of.text ?? "");
  const actions = (): MenuItem[] => [
    props.of.text == null
      ? {
          label: t("ruleSetsPage.update"),
          disabled: props.of.url == null,
          onSelect: () => void updateRuleSet(props.of.name),
        }
      : { label: t("common.edit"), onSelect: edit },
    ...(props.of.url == null
      ? []
      : [
          {
            label: t("ruleSetsPage.editAddress"),
            onSelect: () => void startEditingSetUrl(props.of.name, props.of.url ?? ""),
          },
        ]),
    { type: "separator" },
    { label: t("common.remove"), destructive: true, onSelect: () => void remove(props.of.name) },
  ];
  return (
    <View>
      <ListRow divided menu={isBusy() ? undefined : actions()}>
        <Baseline>
          <Clipped class="w-48" text={props.of.name} />
          <Clipped kind="note" class="flex-1" text={props.of.url ?? listed(lines()?.slice(0, MOST_SHOWN) ?? [])} />
          <Label kind="note" class="tabular-nums">
            {about()}
          </Label>
        </Baseline>
        <If when={props.of.text != null}>
          <Button
            testID={`edit-set-${props.of.name}`}
            variant="ghost"
            accessibilityLabel={t("ruleSetsPage.editOf", { name: props.of.name })}
            label={t("common.edit")}
            disabled={isBusy()}
            onPress={edit}
          />
        </If>
        <Dropdown
          testID={`set-more-${props.of.name}`}
          accessibilityLabel={t("ruleSetsPage.moreFor", { name: props.of.name })}
          disabled={isBusy()}
          items={actions()}
        />
      </ListRow>
      <If when={props.of.error}>
        {(error) => (
          <View class="flex-row items-center gap-3 ps-4 pe-15 pb-2">
            <Label kind="note" tone="danger" class="flex-1">
              {t("common.because", {
                what: props.of.updated == null ? t("ruleSetsPage.failed") : t("ruleSetsPage.failedKept"),
                why: error(),
              })}
            </Label>
            <If when={props.of.url != null}>
              <Button
                testID={`retry-set-${props.of.name}`}
                size="sm"
                accessibilityLabel={t("ruleSetsPage.retryOf", { name: props.of.name })}
                label={t("common.retry")}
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
