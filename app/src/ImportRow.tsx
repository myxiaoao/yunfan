// The setting that brings in the config of another program.
import { signal, View } from "nsh";
import { FileDialog } from "nsh/desktop";
import type { ImportReport, LeftOut } from "app-native";
import { counted, t } from "./i18n";
import {
  addImport,
  closeImport,
  importing,
  importOwner,
  importProblem,
  isImported,
  look,
  needsKernel,
  report,
  setTakesRest,
  summaryOf,
  takesRest,
} from "./imports";
import { status, toggle } from "./kernel";
import { openPage } from "./navigation";
import { targetName } from "./rules";
import { Button } from "./ui/button";
import { Switch } from "./ui/choice";
import { TextField } from "./ui/field";
import { onEscape } from "./ui/keys";
import { Label } from "./ui/label";
import { Problem } from "./ui/layout";
import { glide } from "./ui/motion";
import { Item, Row } from "./ui/surface";

const FILTERS = [
  {
    get name() {
      return t("importRow.fileType");
    },
    extensions: ["yaml", "yml", "conf", "sgmodule", "txt"],
  },
];
/** What was left out is mostly of a few kinds, so some of it tells enough. */
const FEW = 5;

const isTyping = signal(false);
const address = signal("");

export function ImportRow() {
  const choose = async () => {
    const path = await FileDialog.openFile({ filters: FILTERS });
    if (!path) return;
    glide();
    isTyping.set(false);
    await look(path);
  };
  return (
    <Item>
      <Row title={t("importRow.title")} detail={t("importRow.detail")}>
        <Button
          testID="import-file"
          label={t("importRow.chooseFile")}
          disabled={importing() !== null}
          onPress={choose}
        />
        <Button
          testID="import-address"
          label={t("importRow.fromAddress")}
          expanded={isTyping()}
          disabled={importing() !== null}
          onPress={() => {
            glide();
            isTyping.set(!isTyping());
          }}
        />
      </Row>
      <If when={isTyping()}>
        <AddressField />
      </If>
      <If when={importOwner() === null}>
        <ImportSteps />
      </If>
    </Item>
  );
}

/** What the import would do or did, and what went wrong, where it was asked for. */
export function ImportSteps() {
  return (
    <>
      <Problem text={importProblem()} />
      <If when={report()}>{(r) => <Report of={r()} />}</If>
    </>
  );
}

function AddressField() {
  onEscape(() => isTyping.set(false));
  const go = () => {
    if (address().trim()) void look(address());
  };
  return (
    <View class="flex-row items-center gap-2">
      <TextField
        testID="import-url"
        class="flex-1"
        accessibilityLabel={t("importRow.address")}
        placeholder={t("importRow.addressPlaceholder")}
        autoFocus
        value={address()}
        onChange={({ value }) => address.set(value)}
        onSubmit={go}
      />
      <Button testID="import-look" label={t("importRow.look")} busy={importing() === "look"} onPress={go} />
    </View>
  );
}

/** What it adds and what it leaves out, before and after. */
function Report(props: { of: ImportReport }) {
  const showAll = signal(false);
  const skipped = () => props.of.skipped;
  const shown = () => (showAll() ? skipped() : skipped().slice(0, FEW));
  const close = () => {
    glide();
    closeImport();
  };
  const detail = () => {
    if (isImported()) return t("importRow.backedUp");
    const { rules, replaces, known, nodes, follows, picksByName } = props.of;
    const parts = [
      nodes && follows ? t("importRow.asSubscription") : "",
      picksByName && follows ? t("importRow.byName") : "",
      nodes && !follows ? t("importRow.notUpdated") : "",
      rules ? t("importRow.rulesGo", { group: props.of.ruleGroup }) : "",
      replaces ? t("importRow.replacesLast") : "",
      known ? t("importRow.known", { rules: counted("rule", known) }) : "",
    ];
    return parts.join("");
  };
  return (
    <View class="gap-3">
      <View class="gap-1">
        <Label>
          {t(isImported() ? "importRow.added" : "importRow.willAdd", {
            name: props.of.name,
            what: summaryOf(props.of),
          })}
        </Label>
        <If when={detail()}>{(text) => <Label kind="note">{text()}</Label>}</If>
      </View>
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
      <If when={skipped().length}>
        <View class="gap-1">
          <Label kind="detail">{t("importRow.skipped", { items: counted("item", skipped().length) })}</Label>
          <Each of={shown()} key="index">
            {(item: () => LeftOut) => (
              <Label kind="note" class="select-text">
                {t("common.because", { what: item().what, why: item().why })}
              </Label>
            )}
          </Each>
          <If when={skipped().length > shown().length}>
            <View class="flex-row pt-1">
              <Button
                testID="import-all-skipped"
                size="sm"
                label={t("importRow.showSkipped", { items: counted("item", skipped().length) })}
                onPress={() => {
                  glide();
                  showAll.set(true);
                }}
              />
            </View>
          </If>
        </View>
      </If>
      <View class="flex-row items-center justify-end gap-2">
        <If
          when={isImported()}
          else={
            <>
              <Button
                testID="cancel-import"
                label={t("common.cancel")}
                disabled={importing() !== null}
                onPress={close}
              />
              <Button
                testID="add-import"
                variant="primary"
                label={t("importRow.import")}
                busy={importing() === "add"}
                disabled={needsKernel()}
                onPress={addImport}
              />
            </>
          }
        >
          <Button testID="close-import" label={t("common.close")} onPress={close} />
          <If when={props.of.rules}>
            <Button testID="see-import" label={t("importRow.viewRules")} onPress={() => openPage("rules")} />
          </If>
        </If>
      </View>
    </View>
  );
}
