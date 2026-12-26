// Every subscription with its nodes, enabled or not.
import { signal, View, type Signal } from "nsh";
import { Subscriptions, type Node, type Subscription } from "app-native";
import type { MenuItem } from "nsh/desktop";
import { ChainForm } from "./ChainForm";
import { bytes, date, dateTime } from "./format";
import { clauses, counted, listed, t } from "./i18n";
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
  {
    value: null,
    get label() {
      return t("subscriptionsPage.byHand");
    },
  },
  {
    value: 60,
    get label() {
      return t("subscriptionsPage.hourly");
    },
  },
  {
    value: 360,
    get label() {
      return t("subscriptionsPage.sixHourly");
    },
  },
  {
    value: 1440,
    get label() {
      return t("subscriptionsPage.daily");
    },
  },
];

type Way = "url" | "hand" | "chain";
const SOURCES: { value: Way; label: string; testID: string }[] = [
  {
    value: "url",
    get label() {
      return t("subscriptionsPage.link");
    },
    testID: "by-url",
  },
  {
    value: "hand",
    get label() {
      return t("subscriptionsPage.nodeLinks");
    },
    testID: "by-hand",
  },
  {
    value: "chain",
    get label() {
      return t("chainForm.title");
    },
    testID: "by-chain",
  },
];

/** What was typed stays while other pages show. */
const way = signal<Way>("url");
const byHand = () => way() === "hand";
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
          {subscriptions().length
            ? t("subscriptionsPage.summary", {
                sources: counted("source", subscriptions().length),
                nodes: counted("node", nodes()),
              })
            : ""}
        </Label>
        <Button
          testID="open-add-subscription"
          label={t("subscriptionsPage.create")}
          expanded={isAdding()}
          onPress={flip}
        />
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
          <Empty text={t("subscriptionsPage.none")}>
            <View class="flex-row gap-2">
              <Button variant="primary" label={t("subscriptionsPage.create")} onPress={flip} />
              <Button
                testID="go-import"
                label={t("subscriptionsPage.import")}
                onPress={() => openSettings("tools", "settingsPage.data")}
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
      <Tabs
        accessibilityLabel={t("subscriptionsPage.how")}
        of={SOURCES}
        value={way()}
        onChange={({ value }) => way.set(value)}
      />
      <If
        when={way() === "chain"}
        else={
          <View class="flex-row items-start gap-2">
            <TextField
              testID="add-name"
              class="w-40"
              accessibilityLabel={t("subscriptionsPage.name")}
              placeholder={t("subscriptionsPage.name")}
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
                  accessibilityLabel={t("subscriptionsPage.link")}
                  placeholder={t("subscriptionsPage.linkPlaceholder")}
                  value={url()}
                  onChange={(e) => url.set(e.value)}
                  onSubmit={add}
                />
              }
            >
              <LinksField value={links()} onChange={(value) => links.set(value)} />
            </If>
            <Button testID="add" variant="primary" label={t("common.add")} busy={adding()} onPress={add} />
          </View>
        }
      >
        <ChainForm
          onDone={() => {
            glide();
            setAdding(false);
          }}
        />
      </If>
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
      accessibilityLabel={t("subscriptionsPage.nodeLinks")}
      placeholder={t("subscriptionsPage.nodesPlaceholder")}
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
      title: t("subscriptionsPage.askRemove", { name: props.of.name }),
      description: t("subscriptionsPage.askRemoveDetail", { nodes: counted("node", props.of.nodes.length) }),
      action: t("common.delete"),
    });
    if (goOn) run(() => Subscriptions.remove(id()));
  };
  const removeNode = async (index: number, name: string) => {
    const goOn = await confirm({
      title: t("subscriptionsPage.askRemoveNode", { name }),
      description: t("subscriptionsPage.askRemoveNodeDetail"),
      action: t("common.delete"),
    });
    if (goOn) run(() => Subscriptions.removeNode(id(), index, name));
  };
  const actions = (): MenuItem[] => [
    { label: t("subscriptionsPage.edit"), disabled: editing(), onSelect: () => flip(editing) },
    ...(props.of.broughtIn
      ? [{ label: t("subscriptionsPage.importAgain"), disabled: importing() !== null, onSelect: () => see(id()) }]
      : []),
    { type: "separator" },
    { label: t("common.remove"), destructive: true, onSelect: () => void remove() },
  ];
  return (
    <Frame class="gap-3 p-3">
      <View class="flex-row items-center gap-2">
        <Switch
          testID={`enable-${props.of.name}`}
          accessibilityLabel={t("subscriptionsPage.enableOf", { name: props.of.name })}
          checked={props.of.enabled}
          disabled={working()}
          onChange={({ checked }) => run(() => Subscriptions.setEnabled(id(), checked))}
        />
        <Label kind="title" class="ps-1">
          {props.of.name}
        </Label>
        <Label kind="detail" class="flex-1 truncate">
          {props.of.manual ? t("subscriptionsPage.manual") : props.of.host}
        </Label>
        <If when={!props.of.manual}>
          <Button
            testID={`update-${props.of.name}`}
            accessibilityLabel={t("subscriptionsPage.updateOf", { name: props.of.name })}
            label={t("subscriptionsPage.update")}
            busy={working()}
            onPress={() => run(() => Subscriptions.update(id()))}
          />
        </If>
        <Dropdown
          testID={`subscription-more-${props.of.name}`}
          accessibilityLabel={t("subscriptionsPage.moreFor", { name: props.of.name })}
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
              accessibilityLabel={t("subscriptionsPage.usageOf", { name: props.of.name })}
              share={(props.of.used ?? 0) / total()}
              short={isNearlyUsed(props.of)}
            />
          )}
        </If>
        <Label kind="note">{details(props.of)}</Label>
        <If when={props.of.notices.length}>
          <Label testID={`notices-${props.of.name}`} kind="note" class="select-text">
            {t("subscriptionsPage.notices", { notices: props.of.notices.join(" · ") })}
          </Label>
        </If>
        <If when={newsOf(props.of)}>
          {(text) => (
            <Label testID={`news-${props.of.name}`} kind="note" class="select-text">
              {text()}
            </Label>
          )}
        </If>
      </View>
      <If when={props.of.error}>
        {(error) => (
          <Problem
            text={t("common.because", {
              what: props.of.nodes.length ? t("subscriptionsPage.failedKept") : t("subscriptionsPage.failed"),
              why: error(),
            })}
          />
        )}
      </If>
      <Extras of={props.of} />
      <View class="flex-row items-center gap-1">
        <If when={!props.of.manual}>
          <Select
            testID={`interval-${props.of.name}`}
            align="start"
            accessibilityLabel={t("subscriptionsPage.intervalOf", { name: props.of.name })}
            disabled={working()}
            of={INTERVALS}
            value={props.of.interval ?? null}
            other={t("subscriptionsPage.everyMinutes", { minutes: props.of.interval ?? "" })}
            onChange={({ value }) => run(() => Subscriptions.setInterval(id(), value))}
          />
        </If>
        <View class="flex-1" />
        <Button
          testID={`nodes-${props.of.name}`}
          variant="ghost"
          accessibilityLabel={t("subscriptionsPage.nodesOf", {
            what: open() ? t("subscriptionsPage.hideNodes") : t("subscriptionsPage.showNodes"),
            name: props.of.name,
          })}
          label={open() ? t("subscriptionsPage.hideNodes") : t("subscriptionsPage.showNodes")}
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
              onHide={
                node().key != null && !props.of.manual
                  ? () => run(() => Subscriptions.hideNode(id(), node().key!, !node().hidden))
                  : undefined
              }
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
    listed(
      [
        props.of.rules ? counted("rule", props.of.rules) : "",
        props.of.groups ? counted("policyGroup", props.of.groups) : "",
      ].filter((p) => p !== ""),
    );
  const isLooking = () => importing() === "look" && importOwner() === props.of.id;
  return (
    <>
      <If when={(props.of.rules >= FEW_RULES || isLooking()) && !(isShown() && report())}>
        <View class="flex-row items-center gap-2">
          <Label kind="detail" class="flex-1">
            {props.of.broughtIn ? t("subscriptionsPage.reading") : t("subscriptionsPage.unusedParts", { what: what() })}
          </Label>
          <Button
            testID={`extras-${props.of.name}`}
            size="sm"
            label={t("subscriptionsPage.review")}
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
    if (!isChanged || (await confirmDiscard(t("subscriptionsPage.quoted", { name: props.of.name })))) props.onDone();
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
        accessibilityLabel={t("subscriptionsPage.name")}
        placeholder={t("subscriptionsPage.name")}
        value={name()}
        onChange={(e) => name.set(e.value)}
      />
      <If
        when={props.of.manual}
        else={
          <TextField
            testID="edit-url"
            class="flex-1"
            accessibilityLabel={t("subscriptionsPage.link")}
            placeholder={t("subscriptionsPage.newLink")}
            value={added()}
            onChange={(e) => added.set(e.value)}
            onSubmit={save}
          />
        }
      >
        <LinksField value={added()} onChange={(value) => added.set(value)} />
      </If>
      <Button testID="cancel-edit" label={t("common.cancel")} disabled={working()} onPress={props.onDone} />
      <Button testID="save-edit" variant="primary" label={t("common.save")} busy={working()} onPress={save} />
    </View>
  );
}

function NodeRow(props: { of: Node; disabled: boolean; onRemove?: () => void; onHide?: () => void }) {
  return (
    <View class="flex-row items-center gap-3">
      <Label class="flex-1 truncate" tone={props.of.hidden ? "muted" : undefined}>
        {props.of.name}
      </Label>
      <If when={props.of.chain.length}>
        <Label kind="note">{props.of.chain.join(" → ")}</Label>
      </If>
      <Label kind="note" tone={props.of.issue ? "danger" : undefined}>
        {props.of.issue ?? (props.of.hidden ? t("subscriptionsPage.hidden") : "")}
      </Label>
      <Label kind="note" class="w-20 text-end">
        {props.of.chain.length ? t("chainForm.title") : props.of.protocol}
      </Label>
      <If when={props.onHide}>
        {(hide) => (
          <Button
            testID={`hide-node-${props.of.name}`}
            accessibilityLabel={
              props.of.hidden
                ? t("subscriptionsPage.showNode", { name: props.of.name })
                : t("subscriptionsPage.hideNode", { name: props.of.name })
            }
            variant="ghost"
            size="sm"
            label={props.of.hidden ? t("subscriptionsPage.show") : t("subscriptionsPage.hide")}
            disabled={props.disabled}
            onPress={() => hide()()}
          />
        )}
      </If>
      <If when={props.onRemove}>
        {(remove) => (
          <Button
            testID={`remove-node-${props.of.name}`}
            accessibilityLabel={t("subscriptionsPage.removeNode", { name: props.of.name })}
            variant="ghost"
            size="sm"
            label={t("common.remove")}
            disabled={props.disabled}
            onPress={() => remove()()}
          />
        )}
      </If>
    </View>
  );
}

/** For how long it is told what an update changed, and how many names of each kind. */
const NEWS_MS = 7 * 86_400_000;
const NAMED = 5;

function newsOf(s: Subscription): string {
  if (!s.news || Date.now() - s.news.at > NEWS_MS) return "";
  const some = (key: "added" | "removed" | "renamed", names: string[]) => {
    if (!names.length) return "";
    const more = names.length > NAMED ? t("subscriptionsPage.moreNames", { count: names.length }) : "";
    return t(`subscriptionsPage.${key}`, { names: listed(names.slice(0, NAMED)) + more });
  };
  const { added, removed, renamed } = s.news;
  const what = [
    some("added", added),
    some("removed", removed),
    some(
      "renamed",
      renamed.map((r) => `${r.old} → ${r.new}`),
    ),
  ].filter((part) => part !== "");
  return t("subscriptionsPage.news", { time: dateTime(s.news.at), what: what.join(t("common.semicolon")) });
}

/** What is left of it: the thing people come to look for. */
function allowance(s: Subscription): string {
  const parts: string[] = [];
  if (s.used != null) {
    const left =
      s.total == null
        ? ""
        : t("subscriptionsPage.usedOf", { total: bytes(s.total), left: bytes(Math.max(0, s.total - s.used)) });
    parts.push(t("subscriptionsPage.used", { used: bytes(s.used), left }));
  }
  if (s.runsOut != null) parts.push(t("reminders.runsOut", { date: date(s.runsOut) }));
  if (s.expire != null)
    parts.push(
      s.expire <= Date.now()
        ? t("subscriptionsPage.expired", { date: date(s.expire) })
        : t("subscriptionsPage.expires", { date: date(s.expire) }),
    );
  return clauses(parts);
}

function details(s: Subscription): string {
  const unusable = s.nodes.filter((n) => n.issue != null).length;
  const hidden = s.nodes.filter((n) => n.hidden).length;
  const parts = [
    t("subscriptionsPage.nodes", {
      nodes: counted("node", s.nodes.length),
      unusable: unusable ? t("subscriptionsPage.unusable", { count: unusable }) : "",
    }),
    ...(hidden ? [t("subscriptionsPage.hiddenCount", { count: hidden })] : []),
  ];
  if (!s.manual)
    parts.push(
      s.updated == null ? t("subscriptionsPage.never") : t("subscriptionsPage.updated", { time: dateTime(s.updated) }),
    );
  return parts.join(" · ");
}
