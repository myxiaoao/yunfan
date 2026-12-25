// Copies of the rules, the subscriptions and the settings: going back to one, and files to keep elsewhere.
import { resource, signal } from "nsh";
import { FileDialog } from "nsh/desktop";
import { Backups, type BackupEntry } from "app-native";
import { date, dateTime } from "./format";
import { message, refreshGroups, syncProxy } from "./kernel";
import { read } from "./settings";
import { load } from "./subscriptions";
import { Button } from "./ui/button";
import { confirm } from "./ui/dialog";
import { Label } from "./ui/label";
import { Dropdown } from "./ui/menu";
import { Item, Row } from "./ui/surface";

/** What both ways back do. */
const REPLACES =
  "全部规则、策略组、端口、订阅，以及外观、自动启动等设置都会换成当时的，现在的内容会先另存一份备份。TUN、系统代理和共享的开关不变。";
const FILTERS = [{ name: "云帆备份", extensions: ["json"] }];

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
      title: `恢复到 ${dateTime(entry.time)}？`,
      description: `${REPLACES}那之后加的订阅和规则不会保留，除非再恢复回来。`,
      action: "恢复",
    });
    if (!goOn) return;
    await run(async () => {
      await Backups.restore(entry.time);
      return `已恢复到 ${dateTime(entry.time)}。恢复前的内容也留了备份。`;
    });
  };
  const importFile = () =>
    run(async () => {
      const path = await FileDialog.openFile({ filters: FILTERS });
      if (!path) return null;
      const goOn = await confirm({
        title: "用这个文件替换现在的内容？",
        description: `${REPLACES}只使用自己导出的文件，别人的文件可能把流量引到他的节点。`,
        action: "替换",
      });
      if (!goOn) return null;
      await Backups.importFrom(path);
      return "已恢复。之前的内容也留了备份。";
    });
  const exportFile = () =>
    run(async () => {
      const path = await FileDialog.saveFile({ fileName: `云帆备份 ${date(Date.now())}.json`, filters: FILTERS });
      if (!path) return null;
      await Backups.exportTo(path);
      return "已导出。文件里有订阅链接和密码，不要发给别人。";
    });
  const choices = () =>
    entries().map((e) => ({
      label: `${dateTime(e.time)}  ${e.rules} 条规则，${e.subscriptions} 个订阅`,
      onSelect: () => void restore(e),
    }));
  return (
    <Item>
      <Row
        title="备份"
        detail={
          entries().length
            ? "每次修改规则或订阅前自动备份。导出的文件里有订阅链接和密码，没有加密。"
            : "修改规则或订阅前会自动备份，现在还没有。"
        }
      >
        <Dropdown testID="restore" label="恢复到…" disabled={busy() || !entries().length} items={choices()} />
        <Button testID="import" label="从文件恢复…" disabled={busy()} onPress={importFile} />
        <Button testID="export" label="导出…" disabled={busy()} onPress={exportFile} />
      </Row>
      <If when={note() !== ""}>
        <Label kind="detail" tone={failed() ? "danger" : undefined}>
          {note()}
        </Label>
      </If>
    </Item>
  );
}
