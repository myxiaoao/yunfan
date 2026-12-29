// Copies of the rules, the subscriptions and the settings: going back to one, and files to keep elsewhere.
import { resource, signal, View, type Signal } from "nsh";
import { FileDialog } from "nsh/desktop";
import { Backups, type BackupEntry } from "app-native";
import { date, dateTime, recent } from "./format";
import { counted, t } from "./i18n";
import { message, syncProxy } from "./kernel";
import { read } from "./settings";
import { reloadAll } from "./subscriptions";
import { Button } from "./ui/button";
import { confirm, Dialog } from "./ui/dialog";
import { TextField } from "./ui/field";
import { Label } from "./ui/label";
import { Problem } from "./ui/layout";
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

/** Shows what came back. */
export async function showAll() {
  await Promise.all([reloadAll(), read()]).catch(() => {});
  // The addresses that go around it may have changed.
  await syncProxy();
}

export function BackupRow() {
  const stored = resource(() => Backups.list());
  const entries = () => stored() ?? [];
  const busy = signal(false);
  const note = signal("");
  const failed = signal(false);
  /** Whether the password for a new file is asked for, or that of the one at `path`. */
  const asking = signal<{ path?: string } | null>(null);

  /** `action` gives what to say after it, or nothing when the user cancelled. `changes` tells whether it is there
   * for another state of the app than the one that shows. */
  const run = async (changes: boolean, action: () => Promise<string | null>) => {
    if (busy()) return;
    busy.set(true);
    note.set("");
    failed.set(false);
    try {
      const done = await action();
      note.set(done ?? "");
      if (changes && done !== null) await showAll();
    } catch (e) {
      failed.set(true);
      note.set(message(e));
    } finally {
      stored.refetch();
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
    await run(true, async () => {
      await Backups.restore(entry.time);
      return t("backupRow.restored", { time: dateTime(entry.time) });
    });
  };
  const cancel = () => asking.set(null);
  /** Opens a file that has a password, or tells why not. */
  const unlock = async (path: string, password: string) => {
    await Backups.importFrom(path, password);
    asking.set(null);
    await run(true, async () => t("backupRow.restoredFile"));
  };
  const importFile = () =>
    run(true, async () => {
      const path = await FileDialog.openFile({ filters: FILTERS });
      if (!path) return null;
      if (await Backups.isLocked(path)) {
        asking.set({ path });
        return null;
      }
      const goOn = await confirm({
        title: t("backupRow.askFile"),
        description: t("backupRow.askFileDetail", { replaces: replaces() }),
        action: t("backupRow.replace"),
      });
      if (!goOn) return null;
      await Backups.importFrom(path, "");
      return t("backupRow.restoredFile");
    });
  const exportFile = (password: string) =>
    run(false, async () => {
      const path = await FileDialog.saveFile({
        fileName: t("backupRow.fileName", { date: date(Date.now()) }),
        filters: FILTERS,
      });
      if (!path) return null;
      // Before that, as what goes wrong is told on the page.
      asking.set(null);
      await Backups.exportTo(path, password);
      return password ? t("backupRow.exportedLocked") : t("backupRow.exported");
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
        <Button testID="export" label={t("backupRow.export")} disabled={busy()} onPress={() => asking.set({})} />
      </Row>
      <If when={note() !== ""}>
        <Label kind="detail" tone={failed() ? "danger" : undefined}>
          {note()}
        </Label>
      </If>
      <Dialog open={asking() !== null} accessibilityLabel={t("backupRow.password")} onClose={cancel}>
        <If when={asking()}>
          {(file) => (
            <If when={file().path} else={<NewPassword onCancel={cancel} onDone={exportFile} />}>
              {(path) => <OldPassword onCancel={cancel} onDone={(password) => unlock(path(), password)} />}
            </If>
          )}
        </If>
      </Dialog>
    </Item>
  );
}

/** Asks for the password of a new file. Without any the file is as before. */
function NewPassword(props: { onCancel: () => void; onDone: (password: string) => Promise<void> }) {
  const password = signal("");
  const again = signal("");
  // Not while the second one is still being typed.
  const differs = () => again().length >= password().length && password() !== again();
  const isReady = () => password() === again();
  const done = () => {
    if (isReady()) void props.onDone(password());
  };
  return (
    <>
      <View class="gap-1">
        <Label kind="title">{t("backupRow.exportTitle")}</Label>
        <Label kind="detail">{t("backupRow.exportDetail")}</Label>
      </View>
      <Password id="backup-password" label={t("backupRow.passwordOptional")} of={password} onSubmit={done} autoFocus />
      <If when={password()}>
        <Password id="backup-password-again" label={t("backupRow.passwordAgain")} of={again} onSubmit={done} />
      </If>
      <Problem text={differs() ? t("backupRow.passwordsDiffer") : ""} />
      <View class="flex-row justify-end gap-2">
        <Button testID="cancel-password" label={t("common.cancel")} onPress={props.onCancel} />
        <Button
          testID="save-backup"
          variant="primary"
          label={t("backupRow.export")}
          disabled={!isReady()}
          onPress={done}
        />
      </View>
    </>
  );
}

/** Asks for the password of a file. With it the file takes the place of what there is, which is said here. */
function OldPassword(props: { onCancel: () => void; onDone: (password: string) => Promise<void> }) {
  const password = signal("");
  const busy = signal(false);
  const problem = signal("");
  const done = async () => {
    if (busy() || !password()) return;
    busy.set(true);
    problem.set("");
    await props.onDone(password()).catch((e) => problem.set(message(e)));
    busy.set(false);
  };
  return (
    <>
      <View class="gap-1">
        <Label kind="title">{t("backupRow.askFile")}</Label>
        <Label kind="detail">{t("backupRow.askFileDetail", { replaces: replaces() })}</Label>
      </View>
      <Password id="backup-password" label={t("backupRow.password")} of={password} onSubmit={done} autoFocus />
      <Problem text={problem()} />
      <View class="flex-row justify-end gap-2">
        <Button testID="cancel-password" label={t("common.cancel")} onPress={props.onCancel} />
        <Button
          testID="unlock-backup"
          variant="danger"
          label={t("backupRow.replace")}
          busy={busy()}
          disabled={!password()}
          onPress={done}
        />
      </View>
    </>
  );
}

function Password(props: { id: string; label: string; of: Signal<string>; onSubmit: () => void; autoFocus?: boolean }) {
  return (
    <TextField
      testID={props.id}
      masked
      autoFocus={props.autoFocus}
      accessibilityLabel={props.label}
      placeholder={props.label}
      value={props.of()}
      onChange={({ value }) => props.of.set(value)}
      onSubmit={props.onSubmit}
    />
  );
}
