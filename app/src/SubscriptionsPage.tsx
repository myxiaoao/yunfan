// Every subscription with its nodes, enabled or not.
import { signal, Text, View } from "nsh";
import { Subscriptions, type Node, type Subscription } from "app-native";
import { bytes, date, dateTime } from "./format";
import { act, busy, problem, subscriptions } from "./subscriptions";
import { Button } from "./ui/button";
import { Choices, Switch } from "./ui/choice";
import { TextField } from "./ui/field";
import { Empty, Page, Problem } from "./ui/layout";

const INTERVALS: { value: number | null; label: string }[] = [
  { value: null, label: "手动更新" },
  { value: 60, label: "每小时" },
  { value: 360, label: "每 6 小时" },
  { value: 1440, label: "每天" },
];

export function SubscriptionsPage() {
  return (
    <Page>
      <AddForm />
      <Problem text={problem()} />
      <If when={!subscriptions().length}>
        <Empty text="还没有订阅，在上面填写名称和链接来添加" />
      </If>
      <Each of={subscriptions()} key={(s: Subscription) => s.id}>
        {(subscription) => <Card of={subscription()} />}
      </Each>
    </Page>
  );
}

function AddForm() {
  const name = signal("");
  const url = signal("");
  const adding = () => busy().includes("add");
  const add = async () => {
    if (await act("add", () => Subscriptions.add(name(), url()))) {
      name.set("");
      url.set("");
    }
  };
  return (
    <View class="flex-row items-center gap-2">
      <TextField
        testID="add-name"
        class="w-40"
        accessibilityLabel="订阅名称"
        placeholder="名称"
        value={name()}
        onChange={(e) => name.set(e.value)}
      />
      <TextField
        testID="add-url"
        class="flex-1"
        accessibilityLabel="订阅链接"
        placeholder="订阅链接"
        value={url()}
        onChange={(e) => url.set(e.value)}
        onSubmit={add}
      />
      <Button testID="add" variant="primary" label={adding() ? "添加中…" : "添加"} disabled={adding()} onPress={add} />
    </View>
  );
}

function Card(props: { of: Subscription }) {
  const open = signal(false);
  const removing = signal(false);
  const editing = signal(false);
  const id = () => props.of.id;
  const working = () => busy().includes(id());
  const run = (action: () => Promise<unknown>) => void act(id(), action);
  return (
    <View class="gap-2 rounded-lg border border-border p-3">
      <View class="flex-row items-center gap-3">
        <Switch
          testID={`enable-${props.of.name}`}
          accessibilityLabel={`启用 ${props.of.name}`}
          checked={props.of.enabled}
          disabled={working()}
          onChange={({ checked }) => run(() => Subscriptions.setEnabled(id(), checked))}
        />
        <Text class="font-medium text-foreground">{props.of.name}</Text>
        <Text class="flex-1 text-sm text-muted-foreground truncate">{props.of.host}</Text>
        <If when={!removing()}>
          <Button
            testID={`update-${props.of.name}`}
            label={working() ? "处理中…" : "更新"}
            disabled={working()}
            onPress={() => run(() => Subscriptions.update(id()))}
          />
          <Button
            testID={`edit-${props.of.name}`}
            label={editing() ? "取消编辑" : "编辑"}
            disabled={working()}
            onPress={() => editing.set(!editing())}
          />
          <Button
            testID={`remove-${props.of.name}`}
            label="删除"
            disabled={working()}
            onPress={() => removing.set(true)}
          />
        </If>
        <If when={removing()}>
          <Button label="取消" onPress={() => removing.set(false)} />
          <Button
            testID={`confirm-${props.of.name}`}
            variant="danger"
            label="确认删除"
            disabled={working()}
            onPress={() => run(() => Subscriptions.remove(id()))}
          />
        </If>
      </View>
      <If when={editing()}>
        <EditForm of={props.of} onDone={() => editing.set(false)} />
      </If>
      <Text class="text-sm text-muted-foreground">{details(props.of)}</Text>
      <If when={props.of.error}>
        {(error) => (
          <Problem text={`${props.of.nodes.length ? "更新失败，仍在使用上次的节点" : "下载失败"}：${error()}`} />
        )}
      </If>
      <View class="flex-row items-center gap-1">
        <Choices
          accessibilityLabel={`${props.of.name} 的更新间隔`}
          of={INTERVALS}
          value={props.of.interval ?? null}
          onChange={({ value }) => run(() => Subscriptions.setInterval(id(), value))}
        />
        <View class="flex-1" />
        <Button
          testID={`nodes-${props.of.name}`}
          variant="ghost"
          size="sm"
          label={open() ? "收起节点" : "查看节点"}
          expanded={open()}
          onPress={() => open.set(!open())}
        />
      </View>
      <If when={open()}>
        <Each of={props.of.nodes}>{(node) => <NodeRow of={node()} />}</Each>
      </If>
    </View>
  );
}

function EditForm(props: { of: Subscription; onDone: () => void }) {
  const name = signal(props.of.name);
  const url = signal("");
  const working = () => busy().includes(props.of.id);
  const save = async () => {
    if (await act(props.of.id, () => Subscriptions.edit(props.of.id, name(), url() || null))) props.onDone();
  };
  return (
    <View class="flex-row items-center gap-2">
      <TextField
        testID="edit-name"
        class="w-40"
        accessibilityLabel="订阅名称"
        placeholder="名称"
        value={name()}
        onChange={(e) => name.set(e.value)}
      />
      <TextField
        testID="edit-url"
        class="flex-1"
        accessibilityLabel="订阅链接"
        placeholder="新的订阅链接，留空则不修改"
        value={url()}
        onChange={(e) => url.set(e.value)}
        onSubmit={save}
      />
      <Button
        testID="save-edit"
        variant="primary"
        label={working() ? "保存中…" : "保存"}
        disabled={working()}
        onPress={save}
      />
    </View>
  );
}

function NodeRow(props: { of: Node }) {
  return (
    <View class="flex-row items-center gap-3">
      <Text class="flex-1 text-sm text-foreground truncate">{props.of.name}</Text>
      <Text class="text-xs text-destructive">{props.of.issue ?? ""}</Text>
      <Text class="w-20 text-right text-xs text-muted-foreground">{props.of.protocol}</Text>
    </View>
  );
}

function details(s: Subscription): string {
  const unusable = s.nodes.filter((n) => n.issue != null).length;
  const parts = [`${s.nodes.length} 个节点${unusable ? `（${unusable} 个不可用）` : ""}`];
  if (s.used != null) parts.push(`已用 ${bytes(s.used)}${s.total == null ? "" : ` / ${bytes(s.total)}`}`);
  if (s.expire != null) parts.push(`${date(s.expire)} 到期`);
  parts.push(s.updated == null ? "从未更新成功" : `更新于 ${dateTime(s.updated)}`);
  return parts.join(" · ");
}
