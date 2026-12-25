// Every subscription with its nodes, enabled or not.
import { signal, View, type Signal } from "nsh";
import { Subscriptions, type Node, type Subscription } from "app-native";
import type { MenuItem } from "nsh/desktop";
import { bytes, date, dateTime } from "./format";
import { ImportSteps } from "./ImportRow";
import { importing, importOwner, lookInto, report } from "./imports";
import { isAdding, openSettings, setAdding } from "./navigation";
import { PageBar } from "./PageBar";
import { NextStep } from "./NextStep";
import { isNearlyUsed, remindersOf } from "./reminders";
import { isNew } from "./steps";
import { act, busy, problem, subscriptions } from "./subscriptions";
import { Button } from "./ui/button";
import { Switch, Tabs } from "./ui/choice";
import { confirm, confirmDiscard } from "./ui/dialog";
import { TextField } from "./ui/field";
import { onEscape } from "./ui/keys";
import { Label } from "./ui/label";
import { Empty, Page, Problem } from "./ui/layout";
import { glide } from "./ui/motion";
import { Dropdown } from "./ui/menu";
import { Select } from "./ui/select";
import { Card as Frame, Meter, OpenForm } from "./ui/surface";

const INTERVALS: { value: number | null; label: string }[] = [
  { value: null, label: "手动更新" },
  { value: 60, label: "每小时更新" },
  { value: 360, label: "每 6 小时更新" },
  { value: 1440, label: "每天更新" },
];

const SOURCES = [
  { value: false, label: "订阅链接", testID: "by-url" },
  { value: true, label: "节点链接", testID: "by-hand" },
];

/** What was typed stays while other pages show. */
const byHand = signal(false);
const url = signal("");
const links = signal("");

export function SubscriptionsPage() {
  const nodes = () => subscriptions().reduce((sum, s) => sum + s.nodes.length, 0);
  const flip = () => {
    glide();
    setAdding(!isAdding());
  };
  return (
    <View class="flex-1">
      <PageBar narrow>
        <Label kind="detail" class="flex-1 truncate px-1 tabular-nums">
          {subscriptions().length ? `${subscriptions().length} 个来源，共 ${nodes()} 个节点` : ""}
        </Label>
        <Button testID="open-add-subscription" label="添加订阅…" expanded={isAdding()} onPress={flip} />
      </PageBar>
      <Page narrow>
        <If when={isAdding()}>
          <OpenForm>
            <AddForm />
          </OpenForm>
        </If>
        <Problem text={problem()} />
        <If when={isNew() && subscriptions().length}>
          <NextStep />
        </If>
        <If when={!subscriptions().length && !isAdding()}>
          <Empty text="还没有节点。添加订阅链接，或直接粘贴节点链接。">
            <View class="flex-row gap-2">
              <Button variant="primary" label="添加订阅…" onPress={flip} />
              <Button
                testID="go-import"
                label="从 Clash、Surge 导入…"
                onPress={() => openSettings("tools", "导入和备份")}
              />
            </View>
          </Empty>
        </If>
        <Each of={subscriptions()} key={(s: Subscription) => s.id}>
          {(subscription) => <Card of={subscription()} />}
        </Each>
      </Page>
    </View>
  );
}

function AddForm() {
  onEscape(() => setAdding(false));
  const name = signal("");
  const adding = () => busy().includes("add");
  const add = async () => {
    const isLink = !byHand();
    const added = await act("add", () =>
      isLink ? Subscriptions.add(name(), url()) : Subscriptions.addManual(name(), links()),
    );
    if (!added) return;
    glide();
    setAdding(false);
    name.set("");
    if (isLink) url.set("");
    else links.set("");
  };
  return (
    <View class="gap-2">
      <Tabs accessibilityLabel="添加方式" of={SOURCES} value={byHand()} onChange={({ value }) => byHand.set(value)} />
      <View class="flex-row items-start gap-2">
        <TextField
          testID="add-name"
          class="w-40"
          accessibilityLabel="名称"
          placeholder="名称"
          autoFocus
          value={name()}
          onChange={(e) => name.set(e.value)}
        />
        <If
          when={byHand()}
          else={
            <TextField
              testID="add-url"
              class="flex-1"
              accessibilityLabel="订阅链接"
              placeholder="https:// 开头的订阅链接"
              value={url()}
              onChange={(e) => url.set(e.value)}
              onSubmit={add}
            />
          }
        >
          <LinksField value={links()} onChange={(value) => links.set(value)} />
        </If>
        <Button testID="add" variant="primary" label="添加" busy={adding()} onPress={add} />
      </View>
    </View>
  );
}

/** Takes share links of nodes. */
function LinksField(props: { value: string; onChange: (value: string) => void }) {
  return (
    <TextField
      testID="node-links"
      multiline
      class="flex-1"
      accessibilityLabel="节点链接"
      placeholder="每行一个节点链接，例如 vless://…、ss://…、socks5://…"
      value={props.value}
      onChange={(e) => props.onChange(e.value)}
    />
  );
}

function Card(props: { of: Subscription }) {
  const open = signal(false);
  const editing = signal(false);
  const id = () => props.of.id;
  const working = () => busy().includes(id());
  /** Whether it ends soon. A failure has its own words below. */
  const isEnding = () => remindersOf(props.of).some((r) => !r.isFailure);
  /** Opens or closes a part of the card. */
  const flip = (part: Signal<boolean>) => {
    glide();
    part.set(!part());
  };
  const run = (action: () => Promise<unknown>) => void act(id(), action);
  const remove = async () => {
    const goOn = await confirm({
      title: `删除「${props.of.name}」？`,
      description: `它的 ${props.of.nodes.length} 个节点会从策略组中移除。之后可以在设置的“备份”中恢复。`,
      action: "删除",
    });
    if (goOn) run(() => Subscriptions.remove(id()));
  };
  const removeNode = async (index: number, name: string) => {
    const goOn = await confirm({
      title: `删除节点「${name}」？`,
      description: "它的链接只在这里。之后可以在设置的“备份”中恢复。",
      action: "删除",
    });
    if (goOn) run(() => Subscriptions.removeNode(id(), index, name));
  };
  const actions = (): MenuItem[] => [
    { label: "编辑…", disabled: editing(), onSelect: () => flip(editing) },
    ...(props.of.broughtIn
      ? [{ label: "重新导入规则和策略组…", disabled: importing() !== null, onSelect: () => see(id()) }]
      : []),
    { type: "separator" },
    { label: "删除…", destructive: true, onSelect: () => void remove() },
  ];
  return (
    <Frame class="gap-3 p-3">
      <View class="flex-row items-center gap-2">
        <Switch
          testID={`enable-${props.of.name}`}
          accessibilityLabel={`启用 ${props.of.name}`}
          checked={props.of.enabled}
          disabled={working()}
          onChange={({ checked }) => run(() => Subscriptions.setEnabled(id(), checked))}
        />
        <Label kind="title" class="ps-1">
          {props.of.name}
        </Label>
        <Label kind="detail" class="flex-1 truncate">
          {props.of.manual ? "手动添加的节点" : props.of.host}
        </Label>
        <If when={!props.of.manual}>
          <Button
            testID={`update-${props.of.name}`}
            accessibilityLabel={`更新 ${props.of.name}`}
            label="更新"
            busy={working()}
            onPress={() => run(() => Subscriptions.update(id()))}
          />
        </If>
        <Dropdown
          testID={`subscription-more-${props.of.name}`}
          accessibilityLabel={`${props.of.name} 的更多操作`}
          disabled={working()}
          items={actions()}
        />
      </View>
      <If when={editing()}>
        <EditForm of={props.of} onDone={() => flip(editing)} />
      </If>
      <View class="gap-2">
        <If when={allowance(props.of)}>
          {(text) => <Label tone={isEnding() ? "warning" : undefined}>{text()}</Label>}
        </If>
        <If when={props.of.total}>
          {(total) => (
            <Meter
              accessibilityLabel={`${props.of.name} 已用的流量`}
              share={(props.of.used ?? 0) / total()}
              short={isNearlyUsed(props.of)}
            />
          )}
        </If>
        <Label kind="note">{details(props.of)}</Label>
      </View>
      <If when={props.of.error}>
        {(error) => (
          <Problem text={`${props.of.nodes.length ? "更新失败，仍在使用上次的节点" : "下载失败"}：${error()}`} />
        )}
      </If>
      <Extras of={props.of} />
      <View class="flex-row items-center gap-1">
        <If when={!props.of.manual}>
          <Select
            testID={`interval-${props.of.name}`}
            align="start"
            accessibilityLabel={`${props.of.name} 的更新间隔`}
            disabled={working()}
            of={INTERVALS}
            value={props.of.interval ?? null}
            other={`每 ${props.of.interval} 分钟更新`}
            onChange={({ value }) => run(() => Subscriptions.setInterval(id(), value))}
          />
        </If>
        <View class="flex-1" />
        <Button
          testID={`nodes-${props.of.name}`}
          variant="ghost"
          accessibilityLabel={`${open() ? "收起" : "查看"} ${props.of.name} 的节点`}
          label={open() ? "收起节点" : "查看节点"}
          expanded={open()}
          onPress={() => flip(open)}
        />
      </View>
      <If when={open()}>
        <Each of={props.of.nodes} key="index">
          {(node, index) => (
            <NodeRow
              of={node()}
              disabled={working()}
              onRemove={props.of.manual ? () => void removeNode(index(), node().name) : undefined}
            />
          )}
        </Each>
      </If>
    </Frame>
  );
}

/** Fewer rules than this only say where everything goes. */
const FEW_RULES = 2;

/** Shows what a subscription has besides its nodes, to bring that in. */
function see(id: string) {
  glide();
  void lookInto(id);
}

/** Says that only the nodes of a config are used, and brings the rest in when asked. */
function Extras(props: { of: Subscription }) {
  const isShown = () => importOwner() === props.of.id && (report() !== null || importing() !== null);
  const what = () =>
    [props.of.rules ? `${props.of.rules} 条规则` : "", props.of.groups ? `${props.of.groups} 个策略组` : ""]
      .filter((p) => p !== "")
      .join("、");
  const isLooking = () => importing() === "look" && importOwner() === props.of.id;
  return (
    <>
      <If when={(props.of.rules >= FEW_RULES || isLooking()) && !(isShown() && report())}>
        <View class="flex-row items-center gap-2">
          <Label kind="detail" class="flex-1">
            {props.of.broughtIn ? "正在重新读取它的规则和策略组。" : `它自带的 ${what()}没有使用，云帆只取节点。`}
          </Label>
          <Button
            testID={`extras-${props.of.name}`}
            size="sm"
            label="查看并导入…"
            busy={isLooking()}
            disabled={importing() !== null}
            onPress={() => see(props.of.id)}
          />
        </View>
      </If>
      <If when={importOwner() === props.of.id}>
        <ImportSteps />
      </If>
    </>
  );
}

function EditForm(props: { of: Subscription; onDone: () => void }) {
  onEscape(async () => {
    const isChanged = name() !== props.of.name || added() !== "";
    if (!isChanged || (await confirmDiscard(`「${props.of.name}」`))) props.onDone();
  });
  const name = signal(props.of.name);
  /** A new address, or links of more nodes. */
  const added = signal("");
  const working = () => busy().includes(props.of.id);
  const change = async () => {
    const { id, manual } = props.of;
    await Subscriptions.edit(id, name(), manual ? null : added() || null);
    if (manual && added().trim()) await Subscriptions.addNodes(id, added());
  };
  const save = async () => {
    if (await act(props.of.id, change)) props.onDone();
  };
  return (
    <View class="flex-row items-start gap-2">
      <TextField
        testID="edit-name"
        class="w-40"
        accessibilityLabel="名称"
        placeholder="名称"
        value={name()}
        onChange={(e) => name.set(e.value)}
      />
      <If
        when={props.of.manual}
        else={
          <TextField
            testID="edit-url"
            class="flex-1"
            accessibilityLabel="订阅链接"
            placeholder="新的订阅链接，留空则不修改"
            value={added()}
            onChange={(e) => added.set(e.value)}
            onSubmit={save}
          />
        }
      >
        <LinksField value={added()} onChange={(value) => added.set(value)} />
      </If>
      <Button testID="cancel-edit" label="取消" disabled={working()} onPress={props.onDone} />
      <Button testID="save-edit" variant="primary" label="保存" busy={working()} onPress={save} />
    </View>
  );
}

function NodeRow(props: { of: Node; disabled: boolean; onRemove?: () => void }) {
  return (
    <View class="flex-row items-center gap-3">
      <Label class="flex-1 truncate">{props.of.name}</Label>
      <Label kind="note" tone="danger">
        {props.of.issue ?? ""}
      </Label>
      <Label kind="note" class="w-20 text-end">
        {props.of.protocol}
      </Label>
      <If when={props.onRemove}>
        {(remove) => (
          <Button
            testID={`remove-node-${props.of.name}`}
            accessibilityLabel={`删除节点 ${props.of.name}`}
            variant="ghost"
            size="sm"
            label="删除…"
            disabled={props.disabled}
            onPress={() => remove()()}
          />
        )}
      </If>
    </View>
  );
}

/** What is left of it: the thing people come to look for. */
function allowance(s: Subscription): string {
  const parts: string[] = [];
  if (s.used != null) {
    const left = s.total == null ? "" : ` / ${bytes(s.total)}，还剩 ${bytes(Math.max(0, s.total - s.used))}`;
    parts.push(`已用 ${bytes(s.used)}${left}`);
  }
  if (s.expire != null) parts.push(s.expire <= Date.now() ? `已在 ${date(s.expire)} 到期` : `${date(s.expire)} 到期`);
  return parts.join("，");
}

function details(s: Subscription): string {
  const unusable = s.nodes.filter((n) => n.issue != null).length;
  const parts = [`${s.nodes.length} 个节点${unusable ? `（${unusable} 个不可用）` : ""}`];
  if (!s.manual) parts.push(s.updated == null ? "从未更新成功" : `更新于 ${dateTime(s.updated)}`);
  return parts.join(" · ");
}
