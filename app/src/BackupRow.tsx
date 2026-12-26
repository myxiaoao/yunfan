// Copies of the rules, the subscriptions and the settings: going back to one, and files to keep elsewhere.
import { resource, signal } from "nsh";
import { FileDialog } from "nsh/desktop";
import { Backups, type BackupEntry } from "app-native";
import { date, dateTime, recent } from "./format";
import { counted, t } from "./i18n";
import { message, refreshGroups, syncProxy } from "./kernel";
import { read } from "./settings";
import { load } from "./subscriptions";
import { Button } from "./ui/button";
import { confirm } from "./ui/dialog";
import { Label } from "./ui/label";
import { Dropdown } from "./ui/menu";
import { Item, Row } from "./ui/surface";

/** What both ways back do. */
const replaces = () => t("backupRow.replaces");
const FILTERS = [
  {
    get name() {
      return t("backupRow.fileType");
    },
    extensions: ["json"],
  },
];

export function BackupRow() {
  const stored = resource(() => Backups.list());
  const entries = () => stored() ?? [];
  const busy = signal(false);
  const note = signal("");
  const failed = signal(false);

  /** `action` gives what to say after it, or nothing when the user cancelled. */
  const run = async (action: () => Promise<string | null>) => {
    if (busy()) return;
    busy.set(true);
    note.set("");
    failed.set(false);
    try {
      note.set((await action()) ?? "");
    } catch (e) {
      failed.set(true);
      note.set(message(e));
    } finally {
      stored.refetch();
      await Promise.all([load(), read()]).catch(() => {});
      // The addresses that go around it may have changed.
      await syncProxy();
      await refreshGroups();
      busy.set(false);
    }
  };
  const restore = async (entry: BackupEntry) => {
    const goOn = await confirm({
      title: t("backupRow.askRestore", { time: dateTime(entry.time) }),
      description: t("backupRow.askRestoreDetail", { replaces: replaces() }),
      action: t("backupRow.restore"),
    });
    if (!goOn) return;
    await run(async () => {
      await Backups.restore(entry.time);
      return t("backupRow.restored", { time: dateTime(entry.time) });
    });
  };
  const importFile = () =>
    run(async () => {
      const path = await FileDialog.openFile({ filters: FILTERS });
      if (!path) return null;
      const goOn = await confirm({
        title: t("backupRow.askFile"),
        description: t("backupRow.askFileDetail", { replaces: replaces() }),
        action: t("backupRow.replace"),
      });
      if (!goOn) return null;
      await Backups.importFrom(path);
      return t("backupRow.restoredFile");
    });
  const exportFile = () =>
    run(async () => {
      const path = await FileDialog.saveFile({
        fileName: t("backupRow.fileName", { date: date(Date.now()) }),
        filters: FILTERS,
      });
      if (!path) return null;
      await Backups.exportTo(path);
      return t("backupRow.exported");
    });
  const choices = () =>
    entries().map((e) => ({
      label: t("backupRow.entry", {
        time: recent(e.time),
        rules: counted("rule", e.rules),
        subscriptions: counted("subscription", e.subscriptions),
      }),
      onSelect: () => void restore(e),
    }));
  return (
    <Item>
      <Row title={t("backupRow.title")} detail={entries().length ? t("backupRow.detail") : t("backupRow.none")}>
        <Dropdown
          testID="restore"
          label={t("backupRow.restoreTo")}
          disabled={busy() || !entries().length}
          items={choices()}
        />
        <Button testID="import" label={t("backupRow.fromFile")} disabled={busy()} onPress={importFile} />
        <Button testID="export" label={t("backupRow.export")} disabled={busy()} onPress={exportFile} />
      </Row>
      <If when={note() !== ""}>
        <Label kind="detail" tone={failed() ? "danger" : undefined}>
          {note()}
        </Label>
      </If>
    </Item>
  );
}
