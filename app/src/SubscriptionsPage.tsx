// Every subscription with its nodes, enabled or not.
import { Scroll, signal, Text, View } from "nsh";
import { Button, Input, Switch } from "nsh/base";
import { Subscriptions, type Node, type Subscription } from "app-native";
import { Action, Choice, Empty, FIELD } from "./controls";
import { bytes, date, dateTime } from "./format";
import { act, busy, problem, subscriptions } from "./subscriptions";

const INTERVALS: { minutes: number | null; label: string }[] = [
  { minutes: null, label: "手动更新" },
  { minutes: 60, label: "每小时" },
  { minutes: 360, label: "每 6 小时" },
  { minutes: 1440, label: "每天" },
];

export function SubscriptionsPage() {
  return (
    <Scroll class="flex-1">
      <View class="gap-3 px-4 pb-4">
        <AddForm />
        <If when={problem() !== ""}>
          <Text class="text-sm text-destructive">{problem()}</Text>
        </If>
        <If when={!subscriptions().length}>
          <Empty text="还没有订阅，在上面填写名称和链接来添加" />
        </If>
        <Each of={subscriptions()} key={(s: Subscription) => s.id}>
          {(subscription) => <Card of={subscription()} />}
        </Each>
      </View>
    </Scroll>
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
      <Input testID="add-name" class={`w-40 ${FIELD}`} placeholder="名称" value={name()} onChange={(e) => name.set(e.value)} />
      <Input
        testID="add-url"
        class={`flex-1 ${FIELD}`}
        placeholder="订阅链接"
        value={url()}
        onChange={(e) => url.set(e.value)}
        onSubmit={add}
      />
      <Action testID="add" kind="primary" label={adding() ? "添加中…" : "添加"} disabled={adding()} onPress={add} />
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
          trackClass="w-9 rounded-full bg-muted p-0.5 transition-colors checked:bg-primary"
          thumbClass="size-4 rounded-full bg-background shadow-sm transition-transform checked:translate-x-4"
        />
        <Text class="font-medium text-foreground">{props.of.name}</Text>
        <Text class="flex-1 text-sm text-muted-foreground truncate">
          {props.of.host}
        </Text>
        <If when={!removing()}>
          <Action
            testID={`update-${props.of.name}`}
            label={working() ? "处理中…" : "更新"}
            disabled={working()}
            onPress={() => run(() => Subscriptions.update(id()))}
          />
          <Action
            testID={`edit-${props.of.name}`}
            label={editing() ? "取消编辑" : "编辑"}
            disabled={working()}
            onPress={() => editing.set(!editing())}
          />
          <Action testID={`remove-${props.of.name}`} label="删除" disabled={working()} onPress={() => removing.set(true)} />
        </If>
        <If when={removing()}>
          <Action label="取消" onPress={() => removing.set(false)} />
          <Action
            testID={`confirm-${props.of.name}`}
            kind="danger"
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
      <If when={props.of.error != null}>
        <Text class="text-sm text-destructive">{`${props.of.nodes.length ? "更新失败，仍在使用上次的节点" : "下载失败"}：${props.of.error}`}</Text>
      </If>
      <View class="flex-row items-center gap-1">
        <Each of={INTERVALS} key={(i: (typeof INTERVALS)[number]) => i.label}>
          {(option) => (
            <Choice
              label={option().label}
              chosen={(props.of.interval ?? null) === option().minutes}
              onPress={() => run(() => Subscriptions.setInterval(id(), option().minutes))}
            />
          )}
        </Each>
        <View class="flex-1" />
        <Button testID={`nodes-${props.of.name}`} onPress={() => open.set(!open())} class="px-2 py-1 active:opacity-70">
          <Text class="text-xs text-foreground">{open() ? "收起节点" : "查看节点"}</Text>
        </Button>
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
      <Input testID="edit-name" class={`w-40 ${FIELD}`} placeholder="名称" value={name()} onChange={(e) => name.set(e.value)} />
      <Input
        testID="edit-url"
        class={`flex-1 ${FIELD}`}
        placeholder="新的订阅链接，留空则不修改"
        value={url()}
        onChange={(e) => url.set(e.value)}
        onSubmit={save}
      />
      <Action testID="save-edit" kind="primary" label={working() ? "保存中…" : "保存"} disabled={working()} onPress={save} />
    </View>
  );
}

function NodeRow(props: { of: Node }) {
  return (
    <View class="flex-row items-center gap-3">
      <Text class="flex-1 text-sm text-foreground truncate">
        {props.of.name}
      </Text>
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
