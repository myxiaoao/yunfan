// What stands in a row's place while it changes. One row changes at a time, and what was typed stays
// while other pages show.
import { signal, View, type JSX } from "nsh";
import type { Condition, Rule } from "app-native";
import { t } from "./i18n";
import { ConditionFields, followGroup, isAboutProgram } from "./RulePanels";
import { RightsNotice } from "./RulesTabs";
import { changingSets, editRuleSet, setRuleSetUrl } from "./rule-sets";
import { assignRule, editGroup, editRule, saving } from "./rules";
import { Button } from "./ui/button";
import { confirmDiscard } from "./ui/dialog";
import { TextField } from "./ui/field";
import { onEscape } from "./ui/keys";
import { Label } from "./ui/label";
import { ListEditor } from "./ui/list";

/** `id` is a rule's key, or the name of a group or a set. */
type Editing =
  | { what: "rule"; id: string; title: string; condition: Condition | null; note: string }
  | { what: "new-group"; id: string; name: string }
  | { what: "group"; id: string; name: string; detail: string }
  | { what: "set"; id: string; text: string }
  | { what: "set-url"; id: string; url: string };

const editing = signal<Editing | null>(null);

export const isEdited = (what: Editing["what"], id: string) => editing()?.what === what && editing()?.id === id;

/** As it was when it opened. */
let opened = "";

/** Opens an editor. One with something typed in it is not closed without asking. */
async function start(next: Editing) {
  if (isEdited(next.what, next.id) || !(await close())) return;
  opened = JSON.stringify(next);
  editing.set(next);
}

/** Whether nothing is edited any more. */
async function close(): Promise<boolean> {
  const now = editing();
  if (now && JSON.stringify(now) !== opened && !(await confirmDiscard(nameOf(now)))) return false;
  editing.set(null);
  return true;
}

function nameOf(it: Editing): string {
  if (it.what === "rule") return t("ruleEditors.rule", { title: it.title });
  if (it.what === "set" || it.what === "set-url") return t("ruleEditors.ruleSet", { name: it.id });
  return it.what === "group" ? t("ruleEditors.group", { name: it.id }) : t("ruleEditors.newGroupOf");
}

export const startEditingRule = (rule: Rule) =>
  start({
    what: "rule",
    id: rule.key,
    title: `${rule.label} ${rule.value}`,
    condition: rule.simple ?? null,
    note: rule.note,
  });
export const startNewGroup = (rule: Rule) => start({ what: "new-group", id: rule.key, name: "" });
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
) => editing.update((now) => now && ({ ...now, ...part } as Editing));

/** Ends the change once it is made. */
async function finish(save: Promise<boolean>) {
  if (await save) editing.set(null);
}

function Actions(props: { label: string; onSave: () => void }) {
  return (
    <>
      <Button testID="cancel-edit" label={t("common.cancel")} onPress={() => editing.set(null)} />
      <Button
        testID="save-edit"
        variant="primary"
        label={props.label}
        busy={saving() || changingSets()}
        onPress={props.onSave}
      />
    </>
  );
}

function Editor(props: { children?: JSX.Element }) {
  onEscape(() => void close());
  return <ListEditor>{props.children}</ListEditor>;
}

export function EditRuleRow() {
  const save = () => {
    const now = current("rule");
    if (now) void finish(editRule(now.id, now.condition, now.note));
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
    if (now) void finish(assignRule(now.id, now.name));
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
