// What a config would bring in, one by one, before anything changes, and what came of it after.
import { signal, View } from "nsh";
import type { ImportedGroup, ImportedRule, ImportReport, LeftOut } from "app-native";
import { counted, language, listed, t } from "./i18n";
import {
  addImport,
  closeImport,
  hasNews,
  importing,
  importProblem,
  isImported,
  isShipped,
  needsKernel,
  report,
  setTakesRest,
  summaryOf,
  takesRest,
} from "./imports";
import { status, toggle } from "./kernel";
import { openPage } from "./navigation";
import { targetName } from "./rules";
import { matches } from "./search";
import { Button } from "./ui/button";
import { Switch, Tabs } from "./ui/choice";
import { Dialog } from "./ui/dialog";
import { TextField } from "./ui/field";
import { Label } from "./ui/label";
import { Empty, Problem } from "./ui/layout";
import { Framed, List, ListRow } from "./ui/list";
import { Row } from "./ui/surface";

type Part = "rules" | "groups" | "sets" | "skipped";
/** One line of any of the lists: what it is, where it leads or how it works, and more of it. */
interface Line {
  what: string;
  how?: string;
  more?: string;
  /** What a search looks at besides. */
  all?: string;
}

export function ImportDialog() {
  return (
    <Dialog open={report() !== null} accessibilityLabel={t("importRow.preview")} onClose={closeImport}>
      <If when={report()}>{(r) => <Preview of={r()} />}</If>
    </Dialog>
  );
}

/** A group can hold every node there is, so some of them tell enough. */
const NAMED = 6;

const ruleLine = (r: ImportedRule): Line => ({ what: r.what, how: targetName(r.target) });
const groupLine = (g: ImportedGroup): Line => ({
  what: g.name,
  how: t(g.choice === "user" ? "importRow.byUser" : "importRow.byDelay"),
  more:
    listed(g.members.slice(0, NAMED)) +
    (g.members.length > NAMED ? t("subscriptionsPage.moreNames", { count: g.members.length }) : ""),
  all: g.members.join(" "),
});
const skippedLine = (s: LeftOut): Line => ({ what: s.what, more: s.why });

function Preview(props: { of: ImportReport }) {
  const chosen = signal<Part | null>(null);
  const search = signal("");
  const parts = () => {
    const { ruleList, groups, sets, skipped } = props.of;
    const all: { value: Part; label: string; lines: Line[] }[] = [
      { value: "rules", label: t("importRow.rules"), lines: ruleList.map(ruleLine) },
      { value: "groups", label: t("importRow.groups"), lines: groups.map(groupLine) },
      { value: "sets", label: t("importRow.sets"), lines: sets.map((what) => ({ what })) },
      { value: "skipped", label: t("importRow.leftOut"), lines: skipped.map(skippedLine) },
    ];
    // What came in is on the pages by then, and what did not is told nowhere else.
    return all.filter((p) => p.lines.length && (!isImported() || p.value === "skipped"));
  };
  const part = () => parts().find((p) => p.value === chosen()) ?? parts()[0];
  const lines = () =>
    (part()?.lines ?? []).filter((l) => matches(`${l.what} ${l.how ?? ""} ${l.more ?? ""} ${l.all ?? ""}`, search()));
  const effects = () => {
    if (isImported()) return t("importRow.backedUp");
    if (isShipped() && !hasNews()) return t("importRow.shippedThere");
    const between = language() === "zh" ? "" : " ";
    if (isShipped()) return t("importRow.shipped") + (props.of.reorders ? between + t("importRow.reorders") : "");
    const { rules, replaces, known, nodes, follows, picksByName } = props.of;
    return [
      nodes && follows ? t("importRow.asSubscription") : "",
      picksByName && follows ? t("importRow.byName") : "",
      nodes && !follows ? t("importRow.notUpdated") : "",
      rules ? t("importRow.rulesGo", { group: props.of.ruleGroup }) : "",
      replaces ? t("importRow.replacesLast") : "",
      known ? t("importRow.known", { rules: counted("rule", known) }) : "",
    ]
      .filter((sentence) => sentence !== "")
      .join(between);
  };
  return (
    <>
      <View class="gap-1">
        <Label kind="title">
          {isShipped() && !isImported()
            ? t("importRow.shippedTitle", { what: summaryOf(props.of) })
            : t(isImported() ? "importRow.added" : "importRow.willAdd", {
                name: props.of.name,
                what: summaryOf(props.of),
              })}
        </Label>
        <If when={effects()}>{(text) => <Label kind="note">{text()}</Label>}</If>
      </View>
      <If when={part()}>
        {(now) => (
          <View class="min-h-0 shrink gap-2">
            <View class="flex-row items-center gap-3">
              <Tabs
                accessibilityLabel={t("importRow.preview")}
                of={parts().map((p) => ({
                  value: p.value,
                  label: `${p.label} ${p.lines.length}`,
                  testID: `import-${p.value}`,
                }))}
                value={now().value}
                onChange={({ value }) => {
                  chosen.set(value);
                  search.set("");
                }}
              />
              <TextField
                testID="import-search"
                class="min-w-0 flex-1"
                accessibilityLabel={t("importRow.search")}
                placeholder={t("importRow.search")}
                value={search()}
                onChange={({ value }) => search.set(value)}
              />
            </View>
            <Framed>
              <List
                titled
                each={lines()}
                estimatedItemSize={28}
                empty={<Empty text={t("importRow.nothingFound")} onClear={() => search.set("")} />}
              >
                {(line: () => Line) => <PreviewLine of={line()} />}
              </List>
            </Framed>
          </View>
        )}
      </If>
      <If when={isImported() ? null : props.of.rest}>
        {(rest) => (
          <Row title={t("importRow.restTo", { target: targetName(rest()) })} detail={t("importRow.restDetail")}>
            <Switch
              testID="import-rest"
              accessibilityLabel={t("importRow.restKeeps")}
              checked={takesRest()}
              disabled={importing() !== null}
              onChange={({ checked }) => setTakesRest(checked)}
            />
          </Row>
        )}
      </If>
      <If when={needsKernel()}>
        <Row title={t("importRow.needsKernel")} detail={t("importRow.needsKernelDetail")}>
          <Button
            testID="import-start"
            label={t("common.start")}
            busy={status().kind === "starting"}
            onPress={toggle}
          />
        </Row>
      </If>
      <Problem text={importProblem()} />
      <View class="flex-row justify-end gap-2">
        <If
          when={isImported()}
          else={
            <>
              <Button
                testID="cancel-import"
                label={t("common.cancel")}
                disabled={importing() !== null}
                onPress={closeImport}
              />
              <Button
                testID="add-import"
                variant="primary"
                label={t(isShipped() ? "importRow.bringBack" : "importRow.import")}
                busy={importing() === "add"}
                disabled={needsKernel() || !hasNews()}
                onPress={addImport}
              />
            </>
          }
        >
          <Button testID="close-import" label={t("common.close")} onPress={closeImport} />
          <If when={props.of.rules && !isShipped()}>
            <Button
              testID="see-import"
              label={t("importRow.viewRules")}
              onPress={() => {
                closeImport();
                openPage("rules");
              }}
            />
          </If>
        </If>
      </View>
    </>
  );
}

function PreviewLine(props: { of: Line }) {
  return (
    <ListRow>
      <View class="min-w-0 flex-1 py-0.5">
        <Label class="select-text">{props.of.what}</Label>
        <If when={props.of.more}>
          {(more) => (
            <Label kind="note" class="select-text">
              {more()}
            </Label>
          )}
        </If>
      </View>
      <If when={props.of.how}>{(how) => <Label kind="detail">{how()}</Label>}</If>
    </ListRow>
  );
}
