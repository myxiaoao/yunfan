// A policy group while it changes: its name, how it chooses, and what it chooses from.
import { resource, View } from "nsh";
import { Policies } from "app-native";
import { countryName, flaggedName } from "./countries";
import { exitCountries, exitServices } from "./exits";
import { counted, listed, t } from "./i18n";
import { message } from "./kernel";
import {
  candidates,
  changeDraft,
  closeDraft,
  draft,
  leaveDraft,
  patternOf,
  policyProblem,
  REGIONS,
  savePolicy,
  savingPolicy,
  type Choice,
  type Draft,
} from "./policies";
import { targetName } from "./rules";
import { subscriptions } from "./subscriptions";
import { Button, Option, Options } from "./ui/button";
import { Choices, Switch } from "./ui/choice";
import { Field, TextField } from "./ui/field";
import { onEscape } from "./ui/keys";
import { Label } from "./ui/label";
import { Problem } from "./ui/layout";
import { Card } from "./ui/surface";

const WAYS: { value: Choice; label: string; testID: string }[] = [
  {
    value: "user",
    get label() {
      return t("policyEditor.manual");
    },
    testID: "policy-by-hand",
  },
  {
    value: "delay",
    get label() {
      return t("policyEditor.lowestDelay");
    },
    testID: "policy-by-delay",
  },
  {
    value: "speed",
    get label() {
      return t("policyEditor.fastest");
    },
    testID: "policy-by-speed",
  },
];
/** The nodes a preview names. */
const NAMED = 5;

const flip = (list: string[], item: string) => (list.includes(item) ? list.filter((i) => i !== item) : [...list, item]);

export function PolicyEditor() {
  return <If when={draft()}>{(now) => <Editor of={now()} />}</If>;
}

function Editor(props: { of: Draft }) {
  onEscape(() => void leaveDraft());
  return (
    <Card class="gap-4 p-3">
      <View class="flex-row items-center gap-2">
        <TextField
          testID="policy-name"
          class="flex-1"
          accessibilityLabel={t("policyEditor.name")}
          placeholder={t("policyEditor.namePlaceholder")}
          autoFocus
          value={props.of.name}
          onChange={({ value }) => changeDraft({ name: value })}
          onSubmit={savePolicy}
        />
        <Choices
          accessibilityLabel={t("policyEditor.kind")}
          of={WAYS}
          value={props.of.choice}
          onChange={({ value }) => changeDraft({ choice: value })}
        />
      </View>
      <If when={props.of.choice === "speed"}>
        <Label kind="note">{t("policyEditor.fastestDetail")}</Label>
      </If>
      <Chips
        id="include"
        title={t("policyEditor.groups")}
        detail={t("policyEditor.groupsDetail")}
        of={candidates()}
        chosen={props.of.members}
        onChange={(members) => changeDraft({ members })}
      />
      <View class="flex-row items-center gap-3">
        <Label>{t("policyEditor.nodes")}</Label>
        <Switch
          testID="policy-nodes"
          accessibilityLabel={t("policyEditor.nodes")}
          checked={props.of.hasNodes}
          onChange={({ checked }) => changeDraft({ hasNodes: checked })}
        />
      </View>
      <If when={props.of.hasNodes}>
        <NodeFields of={props.of} />
      </If>
      <View class="flex-row items-center gap-3">
        <Switch
          testID="policy-locked"
          accessibilityLabel={t("policyEditor.locked")}
          checked={props.of.locked}
          onChange={({ checked }) => changeDraft({ locked: checked })}
        />
        <View class="flex-1 gap-0.5">
          <Label>{t("policyEditor.locked")}</Label>
          <Label kind="note">{t("policyEditor.lockedDetail")}</Label>
        </View>
      </View>
      <View class="flex-row items-center justify-end gap-2">
        <View class="flex-1">
          <Problem text={policyProblem()?.inDraft ? policyProblem()!.text : ""} />
        </View>
        <Button testID="cancel-policy" label={t("common.cancel")} disabled={savingPolicy()} onPress={closeDraft} />
        <Button
          testID="save-policy"
          variant="primary"
          label={t("common.save")}
          busy={savingPolicy()}
          onPress={savePolicy}
        />
      </View>
    </Card>
  );
}

/** Which nodes the group holds, and what that comes to. */
function NodeFields(props: { of: Draft }) {
  const names = () => [...new Set([...subscriptions().map((s) => s.name), ...props.of.subscriptions])];
  const countries = () => [...new Set([...exitCountries().map((c) => c.country), ...props.of.countries])];
  const found = resource(
    () => ({
      pattern: patternOf(props.of),
      subscriptions: props.of.subscriptions,
      countries: props.of.countries,
      services: props.of.services,
    }),
    (filter) =>
      Policies.preview(filter).then(
        (nodes) => ({ nodes, problem: "" }),
        (e) => ({ nodes: [] as string[], problem: message(e) }),
      ),
  );
  const summary = () => {
    const nodes = found()?.nodes ?? [];
    if (!nodes.length) return t("policyEditor.noNodes");
    const named = listed(nodes.slice(0, NAMED));
    return t("policyEditor.found", {
      nodes: counted("node", nodes.length),
      names: named,
      more: nodes.length > NAMED ? t("policyEditor.more") : "",
    });
  };
  return (
    <>
      <Chips
        id="region"
        title={t("policyEditor.regions")}
        detail={t("policyEditor.regionsDetail")}
        of={REGIONS.map((r) => r.country)}
        nameOf={countryName}
        chosen={props.of.regions}
        onChange={(regions) => changeDraft({ regions })}
      />
      <If when={countries().length} else={<Label kind="note">{t("policyEditor.exitsHint")}</Label>}>
        <Chips
          id="country"
          title={t("policyEditor.exits")}
          detail={t("policyEditor.exitsDetail")}
          of={countries()}
          nameOf={flaggedName}
          chosen={props.of.countries}
          onChange={(chosen) => changeDraft({ countries: chosen })}
        />
        <Chips
          id="service"
          title={t("policyEditor.services")}
          detail={t("policyEditor.servicesDetail")}
          of={[...new Set([...exitServices(), ...props.of.services])]}
          chosen={props.of.services}
          onChange={(chosen) => changeDraft({ services: chosen })}
        />
      </If>
      <Field title={t("policyEditor.pattern")} detail={t("policyEditor.patternDetail")}>
        <TextField
          testID="policy-keyword"
          accessibilityLabel={t("policyEditor.pattern")}
          placeholder={t("policyEditor.patternPlaceholder")}
          value={props.of.keyword}
          onChange={({ value }) => changeDraft({ keyword: value })}
          onSubmit={savePolicy}
        />
      </Field>
      <If when={names().length > 1}>
        <Chips
          id="subscription"
          title={t("policyEditor.subscriptions")}
          detail={t("policyEditor.regionsDetail")}
          of={names()}
          chosen={props.of.subscriptions}
          onChange={(chosen) => changeDraft({ subscriptions: chosen })}
        />
      </If>
      <If when={found()?.problem} else={<Label kind="note">{summary()}</Label>}>
        {(problem) => <Problem text={problem()} />}
      </If>
    </>
  );
}

/** Any number of a few things. */
function Chips(props: {
  id: string;
  title: string;
  detail: string;
  of: string[];
  /** What one says (the name of what a rule can lead to). */
  nameOf?: (item: string) => string;
  chosen: string[];
  onChange: (chosen: string[]) => void;
}) {
  return (
    <Field title={props.title} detail={props.detail}>
      <Options accessibilityLabel={props.title}>
        <Each of={props.of} key={(item: string) => item}>
          {(item) => (
            <Option
              testID={`${props.id}-${item()}`}
              selected={props.chosen.includes(item())}
              onPress={() => props.onChange(flip(props.chosen, item()))}
            >
              <Label>{(props.nameOf ?? targetName)(item())}</Label>
            </Option>
          )}
        </Each>
      </Options>
    </Field>
  );
}
