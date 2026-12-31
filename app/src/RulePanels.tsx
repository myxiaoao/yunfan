// What opens above the rules: a form for a new one, and the question where an address goes.
import { signal, View } from "nsh";
import type { Condition } from "app-native";
import { SERVICES } from "./common";
import { remember } from "./drafts";
import { t } from "./i18n";
import { ruleSets } from "./rule-sets";
import { RightsNotice } from "./RulesTabs";
import { openPage, setRulesView } from "./navigation";
import { mainWay } from "./kernel";
import {
  addRule,
  addRules,
  finding,
  findWay,
  forgetWay,
  MANY_KINDS,
  refuse,
  ruleGroups,
  saving,
  SERVICE,
  targetName,
  targets,
  way,
} from "./rules";
import { Button } from "./ui/button";
import { TextField } from "./ui/field";
import { onEscape } from "./ui/keys";
import { Label } from "./ui/label";
import { glide } from "./ui/motion";
import { Combobox, Select } from "./ui/select";

const KINDS = [
  {
    value: "domain_suffix",
    get label() {
      return t("rulePanels.domain");
    },
    get hint() {
      return t("rulePanels.domainHint");
    },
  },
  {
    value: "domain",
    get label() {
      return t("rulePanels.fullDomain");
    },
    get hint() {
      return t("rulePanels.fullDomainHint");
    },
  },
  {
    value: "domain_keyword",
    get label() {
      return t("rulePanels.keyword");
    },
    get hint() {
      return t("rulePanels.keywordHint");
    },
  },
  {
    value: "process_name",
    get label() {
      return t("rulePanels.app");
    },
    get hint() {
      return t("rulePanels.appHint");
    },
  },
  {
    value: "ip_cidr",
    label: "IP",
    get hint() {
      return t("rulePanels.ipHint");
    },
  },
  {
    value: "port",
    get label() {
      return t("rulePanels.port");
    },
    get hint() {
      return t("rulePanels.portHint");
    },
  },
];
const COMMON = {
  value: SERVICE,
  get label() {
    return t("rulePanels.service");
  },
  hint: "",
};
/** Its value is one of the sets there are. */
const RULE_SET = {
  value: "rule_set",
  get label() {
    return t("rulePanels.ruleSet");
  },
  hint: "",
};

/** How long a new rule stays. */
const TIMES: { value: number | null; label: string }[] = [
  {
    value: null,
    get label() {
      return t("rulePanels.always");
    },
  },
  {
    value: 60,
    get label() {
      return t("rulePanels.hour");
    },
  },
  {
    value: 8 * 60,
    get label() {
      return t("rulePanels.hours");
    },
  },
  {
    value: 24 * 60,
    get label() {
      return t("rulePanels.day");
    },
  },
  {
    value: 7 * 24 * 60,
    get label() {
      return t("rulePanels.week");
    },
  },
];

export type Panel = "add" | "lookup" | null;

/** Kept while other pages show, so a look at the log does not cost what was typed. */
export const panel = signal<Panel>(null);
/** What the list of rules is searched for. */
export const search = signal("");
/** What alone it shows: those never met, those that cannot be, or those of one group. */
export const only = signal<"idle" | "covered" | { group: string } | null>(null);
const draft = signal({
  condition: { kind: "domain_suffix", value: "" } as Condition,
  target: "DIRECT",
  note: "",
  group: "",
  /** The name of a group that comes with this rule, while there is to be one. */
  newGroup: null as string | null,
  minutes: null as number | null,
  /** Whether several values are put in, and the name of the set they become, or empty for a rule each. */
  many: false,
  set: "",
});
/** What stands among the groups and is none. No name begins like these. */
const NEW_GROUP = "\nnew";
const ALL_GROUPS = "\nall";
const asked = signal("");

/** Opens the form for a rule in a group. */
export function addTo(group: string) {
  openForm({ group, newGroup: null });
}

/** Opens the form for a rule that begins a group: there is none without a rule. */
export function addGroup() {
  openForm({ newGroup: "" });
}

function openForm(part: Partial<ReturnType<typeof draft>>) {
  glide();
  // The new one would be out of sight.
  only.set(null);
  // One that ends is in no group of the user's.
  draft.set({ ...draft(), ...part, minutes: null });
  panel.set("add");
  setRulesView("rules");
}

/** Shows the rules of one group. */
export function seeGroup(group: string) {
  only.set({ group });
  setRulesView("rules");
}

/** Shows the rule of a connection, by its words. */
export function showRule(words: string) {
  only.set(null);
  search.set(words);
  setRulesView("rules");
  openPage("rules");
}

/** Goes on with a group under its new name. */
export function followGroup(old: string, name: string) {
  if (draft().group === old) draft.set({ ...draft(), group: name });
  const now = only();
  if (now && typeof now === "object" && now.group === old) only.set({ group: name });
}

/** What a rule matches: the kind, and the value. */
export function ConditionFields(props: {
  of: Condition;
  /** Whether it leaves the keyboard where it is, as one of several does. */
  quiet?: boolean;
  /** Whether it can also be a common service, whose sets are then downloaded. */
  services?: boolean;
  /** Whether several values can be put in, one to a line. */
  many?: boolean;
  onChange: (next: Condition) => void;
  onSubmit: () => void;
}) {
  const kinds = () => [...(props.services ? [COMMON] : []), ...KINDS, ...(ruleSets().length ? [RULE_SET] : [])];
  const isTyped = (kind: string) => KINDS.some((k) => k.value === kind);
  const kind = () => kinds().find((k) => k.value === props.of.kind);
  const isSet = () => props.of.kind === RULE_SET.value;
  const change = (next: string) => {
    // The name of a set is no domain, nor the other way round.
    const keeps = isTyped(props.of.kind) && isTyped(next);
    props.onChange({ kind: next, value: keeps ? props.of.value : "" });
  };
  return (
    <>
      <Select
        testID="rule-kind"
        align="start"
        accessibilityLabel={t("rulePanels.kind")}
        of={kinds()}
        value={props.of.kind}
        other={props.of.kind}
        onChange={({ value }) => change(value)}
      />
      <If when={props.of.kind === SERVICE}>
        <Select
          testID="rule-service"
          fill
          align="start"
          accessibilityLabel={t("rulePanels.serviceName")}
          of={SERVICES.map((s) => ({ value: s.label, label: s.label }))}
          value={props.of.value}
          other={t("rulePanels.chooseService")}
          onChange={({ value }) => props.onChange({ kind: props.of.kind, value })}
        />
      </If>
      <If when={isSet() || isTyped(props.of.kind)}>
        <If
          when={isSet()}
          else={
            <TextField
              testID="rule-value"
              class="flex-1"
              accessibilityLabel={t("rulePanels.value")}
              autoFocus={!props.quiet}
              multiline={props.many}
              autoCorrect={false}
              placeholder={props.many ? t("rulePanels.values") : kind()?.hint}
              value={props.of.value}
              onChange={({ value }) => props.onChange({ kind: props.of.kind, value })}
              onSubmit={props.onSubmit}
            />
          }
        >
          <Combobox
            class="flex-1"
            testID="rule-set"
            inputTestID="rule-set-search"
            accessibilityLabel={t("rulePanels.ruleSet")}
            placeholder={t("rulePanels.chooseSet")}
            items={ruleSets().map((s) => ({ value: s.name, title: s.name }))}
            value={props.of.value}
            onChange={({ value }) => props.onChange({ kind: props.of.kind, value })}
            empty={t("rulePanels.noSet")}
          />
        </If>
      </If>
    </>
  );
}

/** Whether a rule looks at the program. */
export const isAboutProgram = (condition: Condition | null | undefined) => condition?.kind === "process_name";

export function AddForm() {
  onEscape(() => panel.set(null));
  // A group goes with its last rule.
  const group = () => (ruleGroups().some((g) => g.name === draft().group) ? draft().group : "");
  const isNew = () => draft().newGroup !== null && draft().minutes === null;
  const canBeMany = () => MANY_KINDS.includes(draft().condition.kind);
  const isMany = () => draft().many && canBeMany();
  const match = (condition: Condition) => {
    const service = condition.kind === SERVICE && SERVICES.find((s) => s.label === condition.value);
    if (!service) return draft.set({ ...draft(), condition });
    // The others only work through a node.
    const isDirect = draft().target === "DIRECT";
    const target = service.direct ? "DIRECT" : isDirect && mainWay() ? mainWay() : draft().target;
    draft.set({ ...draft(), condition, target });
  };
  const add = async () => {
    const { condition, target, note, minutes, newGroup } = draft();
    const name = isNew() ? newGroup!.trim() : group();
    if (isNew() && !name) return void refuse(t("rulePanels.nameNeeded"));
    const rule = { condition, target, note, group: name, minutes };
    const isSame = remember(draft);
    if (!(await (isMany() ? addRules(rule, draft().set) : addRule(rule)))) return;
    // The next one goes beside it, and may be typed already.
    const beside = draft().newGroup === newGroup ? { group: name, newGroup: null } : {};
    const empty = isSame() ? { condition: { ...condition, value: "" }, note: "", set: "" } : {};
    draft.set({ ...draft(), ...empty, ...beside });
  };
  const places = () => [
    { value: "", label: t("rulePanels.first") },
    ...ruleGroups().map(({ name }) => ({ value: name, label: name })),
    { value: NEW_GROUP, label: t("rulePanels.newGroup") },
    ...(ruleGroups().length ? [{ value: ALL_GROUPS, label: t("rulePanels.manageGroups") }] : []),
  ];
  const place = (value: string) => {
    if (value === ALL_GROUPS) return setRulesView("groups");
    if (value === NEW_GROUP) return draft.set({ ...draft(), newGroup: draft().newGroup ?? "" });
    draft.set({ ...draft(), group: value, newGroup: null });
  };
  return (
    <View class="gap-2">
      <View class="flex-row items-center gap-2">
        <ConditionFields services of={draft().condition} many={isMany()} onChange={match} onSubmit={add} />
        <Select
          testID="new-target"
          accessibilityLabel={t("rulePanels.goesTo")}
          disabled={saving()}
          of={targets().map((t) => ({ value: t, label: targetName(t) }))}
          value={draft().target}
          other={targetName(draft().target)}
          onChange={({ value }) => draft.set({ ...draft(), target: value })}
        />
      </View>
      <View class="flex-row items-center gap-2">
        <TextField
          testID="new-note"
          class="flex-1"
          accessibilityLabel={t("rulePanels.note")}
          placeholder={t("rulePanels.notePlaceholder")}
          value={draft().note}
          onChange={({ value }) => draft.set({ ...draft(), note: value })}
          onSubmit={add}
        />
        <Select
          testID="new-time"
          accessibilityLabel={t("rulePanels.lasts")}
          disabled={saving()}
          of={TIMES}
          value={draft().minutes}
          onChange={({ value }) => draft.set({ ...draft(), minutes: value })}
        />
        {/* One that ends is with its like, before all others. */}
        <If when={draft().minutes === null}>
          <Select
            testID="new-group"
            accessibilityLabel={t("rulePanels.group")}
            disabled={saving()}
            of={places()}
            value={isNew() ? NEW_GROUP : group()}
            onChange={({ value }) => place(value)}
          />
        </If>
        <If when={isNew()}>
          <TextField
            testID="new-group-name"
            class="w-48"
            accessibilityLabel={t("rulePanels.newGroupName")}
            placeholder={t("rulePanels.newGroupName")}
            autoFocus
            value={draft().newGroup ?? ""}
            onChange={({ value }) => draft.set({ ...draft(), newGroup: value })}
            onSubmit={add}
          />
        </If>
        <Button testID="add-rule" variant="primary" label={t("common.add")} busy={saving()} onPress={add} />
      </View>
      <If when={canBeMany()}>
        <View class="flex-row items-center gap-2">
          <Button
            testID="add-many"
            label={isMany() ? t("rulePanels.addOne") : t("rulePanels.addMany")}
            onPress={() => {
              glide();
              draft.set({ ...draft(), many: !draft().many });
            }}
          />
          <If when={isMany()}>
            <TextField
              testID="new-set-name"
              class="flex-1"
              accessibilityLabel={t("rulePanels.setName")}
              placeholder={t("rulePanels.setNamePlaceholder")}
              value={draft().set}
              onChange={({ value }) => draft.set({ ...draft(), set: value })}
              onSubmit={add}
            />
          </If>
        </View>
      </If>
      <If when={draft().condition.kind === SERVICE}>
        <Label kind="note">{t("rulePanels.serviceDetail")}</Label>
      </If>
      <If when={isAboutProgram(draft().condition)}>
        <RightsNotice />
      </If>
    </View>
  );
}

/** Asks the kernel where an address goes. */
export function Lookup() {
  onEscape(() => panel.set(null));
  return (
    <View class="gap-1">
      <View class="flex-row items-center gap-2">
        <TextField
          testID="lookup"
          class="flex-1"
          accessibilityLabel={t("rulePanels.lookup")}
          placeholder={t("rulePanels.lookupPlaceholder")}
          autoFocus
          value={asked()}
          onChange={({ value }) => {
            asked.set(value);
            forgetWay();
          }}
          onSubmit={() => findWay(asked())}
        />
        <Button
          testID="find-way"
          variant="primary"
          label={t("rulePanels.find")}
          busy={finding()}
          onPress={() => findWay(asked())}
        />
      </View>
      <If when={way()}>
        {(found) => (
          <Label testID="way" class="select-text" live>
            {t("rulePanels.found", { condition: found().condition, way: found().path.map(targetName).join(" → ") })}
          </Label>
        )}
      </If>
    </View>
  );
}
