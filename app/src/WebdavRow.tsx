// The setting for backups on a server of the user's.
import { signal, View } from "nsh";
import { Webdav, type WebdavCopy } from "app-native";
import { showAll } from "./BackupRow";
import { dateTime, recent } from "./format";
import { t } from "./i18n";
import { message } from "./kernel";
import { Button } from "./ui/button";
import { Choices } from "./ui/choice";
import { confirm, Dialog } from "./ui/dialog";
import { Field, TextField } from "./ui/field";
import { Label } from "./ui/label";
import { Problem } from "./ui/layout";
import { Item, Row } from "./ui/surface";
import { loadPlace, place } from "./webdav";

const OFTEN = [
  {
    value: "",
    get label() {
      return t("webdav.byHand");
    },
  },
  {
    value: "24",
    get label() {
      return t("webdav.daily");
    },
  },
  {
    value: "168",
    get label() {
      return t("webdav.weekly");
    },
  },
];
/** The newest there are; who looks for an older one finds it on the server. */
const MOST_SHOWN = 12;

export function WebdavRow() {
  void loadPlace().catch((e) => problem.set(message(e)));
  const busy = signal<"send" | "look" | "restore" | null>(null);
  const problem = signal("");
  const note = signal("");
  const isEditing = signal(false);
  const copies = signal<WebdavCopy[] | null>(null);
  const isSet = () => !!place()?.url;

  const run = async (what: "send" | "look" | "restore", action: () => Promise<unknown>) => {
    if (busy()) return;
    busy.set(what);
    problem.set("");
    note.set("");
    try {
      await action();
    } catch (e) {
      problem.set(message(e));
    } finally {
      await loadPlace().catch(() => {});
      busy.set(null);
    }
  };
  const send = () =>
    run("send", async () => {
      await Webdav.backUp();
      note.set(t("webdav.sent"));
    });
  const look = () => run("look", async () => copies.set(await Webdav.copies()));
  const restore = async (copy: WebdavCopy) => {
    copies.set(null);
    const goOn = await confirm({
      title: t("backupRow.askRestore", { time: dateTime(copy.time) }),
      description: t("backupRow.askRestoreDetail", { replaces: t("backupRow.replaces") }),
      action: t("backupRow.restore"),
    });
    if (!goOn) return;
    await run("restore", async () => {
      await Webdav.restore(copy.name);
      await showAll();
      note.set(t("backupRow.restored", { time: dateTime(copy.time) }));
    });
  };
  const detail = () => {
    const now = place();
    if (!now?.url) return t("webdav.detail");
    const last = now.done ? t("webdav.last", { time: recent(now.done) }) : t("webdav.never");
    return `${OFTEN.find((o) => o.value === String(now.hours ?? ""))?.label ?? ""} · ${last}`;
  };
  return (
    <Item>
      <Row title={t("webdav.title")} detail={detail()}>
        <If when={isSet()}>
          <Button
            testID="webdav-look"
            label={t("webdav.look")}
            busy={busy() === "look" || busy() === "restore"}
            onPress={look}
          />
          <Button testID="webdav-send" label={t("webdav.send")} busy={busy() === "send"} onPress={send} />
        </If>
        <Button
          testID="webdav-edit"
          label={isSet() ? t("common.edit") : t("webdav.setUp")}
          onPress={() => isEditing.set(true)}
        />
      </Row>
      <If when={note()}>
        <Label kind="detail">{note()}</Label>
      </If>
      <Problem text={problem() || (place()?.error ? t("webdav.failed", { why: place()!.error! }) : "")} />
      <Dialog open={isEditing()} accessibilityLabel={t("webdav.title")} onClose={() => isEditing.set(false)}>
        <PlaceForm
          onClose={() => isEditing.set(false)}
          onSaved={() => {
            isEditing.set(false);
            // At once, so what is wrong shows while the user is here.
            void send();
          }}
        />
      </Dialog>
      <Dialog open={copies() !== null} accessibilityLabel={t("webdav.look")} onClose={() => copies.set(null)}>
        <Label kind="title">{t("webdav.look")}</Label>
        <If when={copies()?.length} else={<Label kind="detail">{t("webdav.empty")}</Label>}>
          <View class="gap-2">
            <Each of={(copies() ?? []).slice(0, MOST_SHOWN)} key={(c: WebdavCopy) => c.name}>
              {(copy) => (
                <View class="flex-row items-center gap-3">
                  <Label class="tabular-nums">{dateTime(copy().time)}</Label>
                  <Label kind="note" class="flex-1">
                    {copy().own ? t("webdav.thisMac") : t("webdav.otherMac")}
                  </Label>
                  <Button
                    testID={`take-${copy().name}`}
                    size="sm"
                    label={t("backupRow.restore")}
                    onPress={() => void restore(copy())}
                  />
                </View>
              )}
            </Each>
          </View>
        </If>
        <View class="flex-row justify-end">
          <Button testID="webdav-close" label={t("common.close")} onPress={() => copies.set(null)} />
        </View>
      </Dialog>
    </Item>
  );
}

function PlaceForm(props: { onClose: () => void; onSaved: () => void }) {
  const before = place();
  const isNew = !before?.url;
  const url = signal(before?.url ?? "");
  const user = signal(before?.user ?? "");
  const password = signal("");
  const lock = signal("");
  const hours = signal(before?.url ? String(before.hours ?? "") : "24");
  const problem = signal("");
  const save = async () => {
    try {
      await Webdav.set(url(), user(), password(), lock(), hours() ? Number(hours()) : null);
      props.onSaved();
    } catch (e) {
      problem.set(message(e));
    }
  };
  const forget = async () => {
    const goOn = await confirm({
      title: t("webdav.askForget"),
      description: t("webdav.askForgetDetail"),
      action: t("webdav.forget"),
    });
    if (!goOn) return;
    await Webdav.forget();
    await loadPlace();
    props.onClose();
  };
  const kept = () => (isNew ? "" : t("webdav.unchanged"));
  return (
    <>
      <View class="gap-1">
        <Label kind="title">{t("webdav.title")}</Label>
        <Label kind="detail">{t("webdav.formDetail")}</Label>
      </View>
      <Field title={t("webdav.url")}>
        <TextField
          testID="webdav-url"
          autoFocus
          accessibilityLabel={t("webdav.url")}
          placeholder="https://dav.example.com/yunfan"
          value={url()}
          onChange={({ value }) => url.set(value)}
        />
      </Field>
      <View class="flex-row gap-3">
        <View class="flex-1">
          <Field title={t("webdav.user")}>
            <TextField
              testID="webdav-user"
              accessibilityLabel={t("webdav.user")}
              value={user()}
              onChange={({ value }) => user.set(value)}
            />
          </Field>
        </View>
        <View class="flex-1">
          <Field title={t("webdav.password")}>
            <TextField
              testID="webdav-password"
              masked
              accessibilityLabel={t("webdav.password")}
              placeholder={kept()}
              value={password()}
              onChange={({ value }) => password.set(value)}
            />
          </Field>
        </View>
      </View>
      <Field title={t("webdav.lock")} detail={t("webdav.lockDetail")}>
        <TextField
          testID="webdav-lock"
          accessibilityLabel={t("webdav.lock")}
          placeholder={kept()}
          value={lock()}
          onChange={({ value }) => lock.set(value)}
        />
      </Field>
      <Field title={t("webdav.often")}>
        <Choices
          accessibilityLabel={t("webdav.often")}
          of={OFTEN}
          value={hours()}
          onChange={({ value }) => hours.set(value)}
        />
      </Field>
      <Problem text={problem()} />
      <View class="flex-row gap-2">
        <If when={!isNew}>
          <Button testID="webdav-forget" label={t("webdav.forget")} onPress={() => void forget()} />
        </If>
        <View class="flex-1" />
        <Button testID="webdav-cancel" label={t("common.cancel")} onPress={props.onClose} />
        <Button testID="webdav-save" variant="primary" label={t("webdav.save")} onPress={() => void save()} />
      </View>
    </>
  );
}
