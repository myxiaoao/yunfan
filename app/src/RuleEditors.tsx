// What stands in a row's place while it changes. One row changes at a time, and what was typed stays
// while other pages show.
import { View, type JSX } from "nsh";
import type { Condition, Rule } from "app-native";
import { newDraft } from "./drafts";
import { t } from "./i18n";
import { ConditionFields, followGroup, isAboutProgram } from "./RulePanels";
import { RightsNotice } from "./RulesTabs";
import { changingSets, editRuleSet, setRuleSetUrl } from "./rule-sets";
import { assignRule, editGroup, editRule, rules, saving } from "./rules";
import { Button } from "./ui/button";
import { TextField } from "./ui/field";
import { onEscape } from "./ui/keys";
import { Label } from "./ui/label";
import { ListEditor } from "./ui/list";

/** `id` is the name of a group or a set, or a rule itself. `key` was that of the rule when the editor opened. */
type Editing =
  | { what: "rule"; id: string; key: string; title: string; condition: Condition | null; note: string }
  | { what: "new-group"; id: string; key: string; name: string }
  | { what: "group"; id: string; name: string; detail: string }
  | { what: "set"; id: string; text: string }
  | { what: "set-url"; id: string; url: string };

const form = newDraft<Editing>(nameOf);
const editing = form.now;

export const isEdited = (what: Editing["what"], id: string) => editing()?.what === what && editing()?.id === id;

/** A rule by what it is: its place, the first part of its key, changes when others come or go before it. */
export const ruleId = (key: string) => key.slice(key.indexOf(":") + 1);
/** Its key by now. Without it the change is refused, which tells the user that the rule is another. */
const keyNow = ({ id, key }: { id: string; key: string }) => rules().find((r) => ruleId(r.key) === id)?.key ?? key;

/** Opens an editor. The one that is open already stays as it is. */
async function start(next: Editing) {
  if (!isEdited(next.what, next.id)) await form.open(next);
}

function nameOf(it: Editing): string {
  if (it.what === "rule") return t("ruleEditors.rule", { title: it.title });
  if (it.what === "set" || it.what === "set-url") return t("ruleEditors.ruleSet", { name: it.id });
  return it.what === "group" ? t("ruleEditors.group", { name: it.id }) : t("ruleEditors.newGroupOf");
}

const titleOf = (rule: Rule) => `${rule.label} ${rule.value}`;

export const startEditingRule = (rule: Rule) =>
  start({
    what: "rule",
    id: ruleId(rule.key),
    key: rule.key,
    title: titleOf(rule),
    condition: rule.simple ?? null,
    note: rule.note,
  });
export const startNewGroup = (rule: Rule) =>
  start({ what: "new-group", id: ruleId(rule.key), key: rule.key, name: "" });
export const startEditingGroup = (name: string, detail: string) => start({ what: "group", id: name, name, detail });
export const startEditingSet = (name: string, text: string) => start({ what: "set", id: name, text });
export const startEditingSetUrl = (name: string, url: string) => start({ what: "set-url", id: name, url });

/** The one of its kind that changes. */
function current<W extends Editing["what"]>(what: W): Extract<Editing, { what: W }> | null {
  const now = editing();
  return now?.what === what ? (now as Extract<Editing, { what: W }>) : null;
}

const change = (
  part:
    | Partial<Extract<Editing, { what: "rule" }>>
    | { name?: string; detail?: string }
    | { text: string }
    | { url: string },
) => form.change(part as Partial<Editing>);

/** Ends the change once it is made. A group has another name by then. */
const finish = (save: Promise<boolean>) =>
  form.save(
    () => save,
    (sent) => (sent.what === "group" ? { id: sent.name.trim() } : {}),
  );

/** The same for a change of a rule, which gives the key that the rule has by then. */
function finishRule(save: Promise<string | null>) {
  let key: string | null = null;
  return form.save(
    async () => (key = await save) !== null,
    () => {
      const rule = rules().find((r) => r.key === key);
      return rule ? { key: rule.key, id: ruleId(rule.key), title: titleOf(rule) } : {};
    },
  );
}

const isSaving = () => saving() || changingSets();

function Actions(props: { label: string; onSave: () => void }) {
  return (
    <>
      <Button testID="cancel-edit" label={t("common.cancel")} disabled={isSaving()} onPress={form.close} />
      <Button testID="save-edit" variant="primary" label={props.label} busy={isSaving()} onPress={props.onSave} />
    </>
  );
}

function Editor(props: { children?: JSX.Element }) {
  onEscape(() => void form.leave());
  return <ListEditor>{props.children}</ListEditor>;
}

export function EditRuleRow() {
  const save = () => {
    const now = current("rule");
    if (now) void finishRule(editRule(keyNow(now), now.condition, now.note));
  };
  return (
    <Editor>
      <View class="flex-row items-center gap-2">
        <If when={current("rule")?.condition} else={<Label class="flex-1">{current("rule")?.title ?? ""}</Label>}>
          {(condition) => (
            <ConditionFields of={condition()} onChange={(next) => change({ condition: next })} onSubmit={save} />
          )}
        </If>
      </View>
      <View class="flex-row items-center gap-2">
        <TextField
          testID="edit-note"
          class="flex-1"
          accessibilityLabel={t("ruleEditors.note")}
          placeholder={t("ruleEditors.notePlaceholder")}
          value={current("rule")?.note ?? ""}
          onChange={({ value }) => change({ note: value })}
          onSubmit={save}
        />
        <Actions label={t("common.save")} onSave={save} />
      </View>
      <If when={isAboutProgram(current("rule")?.condition)}>
        <RightsNotice />
      </If>
    </Editor>
  );
}

export function NewGroupRow() {
  const save = () => {
    const now = current("new-group");
    if (now) void finishRule(assignRule(keyNow(now), now.name));
  };
  return (
    <Editor>
      <View class="flex-row items-center gap-2">
        <TextField
          testID="group-name"
          class="flex-1"
          accessibilityLabel={t("ruleEditors.newGroup")}
          autoFocus
          placeholder={t("ruleEditors.newGroupPlaceholder")}
          value={current("new-group")?.name ?? ""}
          onChange={({ value }) => change({ name: value })}
          onSubmit={save}
        />
        <Actions label={t("ruleEditors.create")} onSave={save} />
      </View>
    </Editor>
  );
}

export function EditGroupRow() {
  const save = async () => {
    const now = current("group");
    if (!now) return;
    const saved = editGroup(now.id, now.name, now.detail);
    await finish(saved);
    if (await saved) followGroup(now.id, now.name.trim());
  };
  return (
    <Editor>
      <View class="flex-row items-center gap-2">
        <TextField
          testID="group-name"
          class="w-56"
          accessibilityLabel={t("ruleEditors.groupName")}
          autoFocus
          placeholder={t("ruleEditors.groupName")}
          value={current("group")?.name ?? ""}
          onChange={({ value }) => change({ name: value })}
          onSubmit={save}
        />
        <TextField
          testID="group-detail"
          class="flex-1"
          accessibilityLabel={t("ruleEditors.groupDetail")}
          placeholder={t("ruleEditors.groupDetailPlaceholder")}
          value={current("group")?.detail ?? ""}
          onChange={({ value }) => change({ detail: value })}
          onSubmit={save}
        />
        <Actions label={t("common.save")} onSave={save} />
      </View>
    </Editor>
  );
}

export function EditSetRow() {
  const save = () => {
    const now = current("set");
    if (now) void finish(editRuleSet(now.id, now.text));
  };
  return (
    <Editor>
      <Label>{current("set")?.id ?? ""}</Label>
      <SetText autoFocus value={current("set")?.text ?? ""} onChange={(text) => change({ text })} />
      <View class="flex-row items-center gap-2">
        <SetTextNote />
        <Actions label={t("common.save")} onSave={save} />
      </View>
    </Editor>
  );
}

export function EditSetUrlRow() {
  const save = () => {
    const now = current("set-url");
    if (now) void finish(setRuleSetUrl(now.id, now.url));
  };
  return (
    <Editor>
      <Label>{current("set-url")?.id ?? ""}</Label>
      <View class="flex-row items-center gap-2">
        <TextField
          testID="edit-set-url"
          class="flex-1"
          accessibilityLabel={t("ruleEditors.setAddress")}
          autoFocus
          autoCorrect={false}
          value={current("set-url")?.url ?? ""}
          onChange={({ value }) => change({ url: value })}
          onSubmit={save}
        />
        <Actions label={t("common.save")} onSave={save} />
      </View>
      <Label kind="note">{t("ruleEditors.setAddressDetail")}</Label>
    </Editor>
  );
}

/** Takes what is in a set, one condition to a line. */
export function SetText(props: { value: string; autoFocus?: boolean; onChange: (text: string) => void }) {
  return (
    <TextField
      testID="set-text"
      multiline
      autoCorrect={false}
      autoFocus={props.autoFocus}
      class="max-h-72"
      accessibilityLabel={t("ruleEditors.setLines")}
      placeholder={t("ruleEditors.setLinesPlaceholder")}
      value={props.value}
      onChange={({ value }) => props.onChange(value)}
    />
  );
}

export function SetTextNote() {
  return (
    <Label kind="note" class="flex-1">
      {t("ruleEditors.setLinesDetail")}
    </Label>
  );
}
