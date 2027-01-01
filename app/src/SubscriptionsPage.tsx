// Every subscription with its nodes, enabled or not.
import { signal, View, type PasteEvent, type Signal } from "nsh";
import { Codes, Subscriptions, type Found, type Node, type Subscription } from "app-native";
import type { MenuItem } from "nsh/desktop";
import { ChainForm } from "./ChainForm";
import { readClipboard, readDropped, readPasted, readPicked, showSubscriptionCode } from "./codes";
import { newDraft, remember } from "./drafts";
import { bytes, date, recent } from "./format";
import { clauses, counted, listed, t } from "./i18n";
import { importing, importOwner, importProblem, lookInto, report } from "./imports";
import { message } from "./kernel";
import { addSubscription, isAdding, openSettings, setAdding } from "./navigation";
import { PageBar } from "./PageBar";
import { NextStep } from "./NextStep";
import { isNearlyUsed, remindersOf } from "./reminders";
import { matches } from "./search";
import { isNew } from "./steps";
import { act, busy, hideNodes, isLoaded, problem, subscriptions } from "./subscriptions";
import { Button } from "./ui/button";
import { Clipped } from "./ui/clipped";
import { Switch, Tabs } from "./ui/choice";
import { confirm } from "./ui/dialog";
import { TextField } from "./ui/field";
import { onEscape } from "./ui/keys";
import { Baseline, Label } from "./ui/label";
import { Columns, Empty, Page, Problem } from "./ui/layout";
import { glide } from "./ui/motion";
import { Dropdown } from "./ui/menu";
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

/** What stands for all of them where a subscription has its id. */
const ALL = "all";

/** What was typed stays while other pages show. */
const way = signal<Way>("url");
/** What a new one is to be called. */
const newName = signal("");
/** What changes of a subscription. Beside the page, so it is still there after a look at another. */
const edit = newDraft<Edit>((d) => t("subscriptionsPage.quoted", { name: d.of }), glide);

const byHand = () => way() === "hand";
const url = signal("");
const links = signal("");
/** What came of the last picture. */
const codeNote = signal("");
const codeProblem = signal("");

/** Fills the form with what is in a QR code. Whether to add it stays with the user, who sees there what it is. */
async function takeCode(read: () => Promise<Found | null>, note = t("codes.read")) {
  codeNote.set("");
  codeProblem.set("");
  try {
    const found = await read();
    if (!found) return;
    if (found.url == null) {
      way.set("hand");
      links.set([links().trim(), found.links].filter((l) => l !== "").join("\n"));
    } else {
      way.set("url");
      url.set(found.url);
      if (!newName().trim()) newName.set(found.name);
    }
    codeNote.set(note);
  } catch (e) {
    codeProblem.set(message(e));
  }
}

/** The same with a link that a page opened. Any page can, so the form says where it came from. */
export function takeLink(link: string) {
  addSubscription();
  void takeCode(async () => {
    const found = await Codes.asked(link);
    const isTyped = url().trim() !== "" || newName().trim() !== "";
    if (isTyped && url().trim() !== found.url && !(await askToReplace())) return null;
    // A name typed for another one would go with this address.
    newName.set("");
    return found;
  }, t("codes.asked"));
}

const askToReplace = () =>
  confirm({
    title: t("codes.askReplace"),
    description: t("codes.askReplaceDetail"),
    action: t("codes.replace"),
  });

const onPaste = (e: PasteEvent) => void takeCode(() => readPasted(e));

export function SubscriptionsPage() {
  const nodes = () => subscriptions().reduce((sum, s) => sum + s.nodes.length, 0);
  const flip = () => {
    glide();
    setAdding(!isAdding());
  };
  const downloaded = () => subscriptions().filter((s) => s.enabled && !s.manual);
  return (
    <View class="flex-1">
      <PageBar
        narrow
        title={t("page.subscriptions")}
        about={
          subscriptions().length
            ? t("subscriptionsPage.summary", {
                sources: counted("source", subscriptions().length),
                nodes: counted("node", nodes()),
              })
            : ""
        }
      >
        <If when={downloaded().length > 1}>
          <Button
            testID="update-all"
            label={t("subscriptionsPage.updateAll")}
            busy={busy().includes(ALL)}
            onPress={() => void act(ALL, () => Subscriptions.updateAll())}
          />
        </If>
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
        <If when={isLoaded() && !subscriptions().length && !isAdding()}>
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
  const adding = () => busy().includes("add");
  const add = async () => {
    const isLink = !byHand();
    const isSame = remember(() => [newName(), url(), links()]);
    const added = await act("add", () =>
      isLink ? Subscriptions.add(newName(), url()) : Subscriptions.addManual(newName(), links()),
    );
    // While it downloads the user may go on with the next one.
    if (!added || !isSame()) return;
    glide();
    setAdding(false);
    newName.set("");
    if (isLink) url.set("");
    else links.set("");
    codeNote.set("");
  };
  return (
    <View class="gap-2" onFileDrop={({ uris }) => void takeCode(() => readDropped(uris))}>
      <View class="flex-row items-center justify-between">
        <Tabs
          accessibilityLabel={t("subscriptionsPage.how")}
          of={SOURCES}
          value={way()}
          onChange={({ value }) => way.set(value)}
        />
        <If when={way() !== "chain"}>
          <Dropdown
            testID="from-code"
            label={t("codes.title")}
            items={[
              { label: t("codes.fromClipboard"), onSelect: () => void takeCode(readClipboard) },
              { label: t("codes.fromFile"), onSelect: () => void takeCode(readPicked) },
            ]}
          />
        </If>
      </View>
      <If
        when={way() === "chain"}
        else={
          <View class="flex-row items-start gap-2">
            <TextField
              testID="add-name"
              class="w-40"
              accessibilityLabel={t("subscriptionsPage.name")}
              placeholder={t("subscriptionsPage.nameOptional")}
              autoFocus
              value={newName()}
              onPaste={onPaste}
              onChange={(e) => newName.set(e.value)}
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
                  onPaste={onPaste}
                />
              }
            >
              <LinksField value={links()} onChange={(value) => links.set(value)} onPaste={onPaste} />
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
      <If when={way() !== "chain"}>
        <If when={codeProblem()} else={<Label kind="note">{codeNote() || t("codes.hint")}</Label>}>
          <Problem text={codeProblem()} />
        </If>
      </If>
    </View>
  );
}

/** Takes share links of nodes. */
function LinksField(props: { value: string; onChange: (value: string) => void; onPaste?: (e: PasteEvent) => void }) {
  return (
    <TextField
      testID="node-links"
      multiline
      class="flex-1"
      accessibilityLabel={t("subscriptionsPage.nodeLinks")}
      placeholder={t("subscriptionsPage.nodesPlaceholder")}
      value={props.value}
      onChange={(e) => props.onChange(e.value)}
      onPaste={props.onPaste}
    />
  );
}

function Card(props: { of: Subscription }) {
  const open = signal(false);
  const isEdited = () => edit.now()?.id === id();
  const id = () => props.of.id;
  const working = () => busy().includes(id()) || (busy().includes(ALL) && props.of.enabled && !props.of.manual);
  /** Whether it has more rules than the few that only say where everything goes. */
  const hasExtras = () => props.of.rules >= FEW_RULES;
  const isLooking = () => importing() === "look" && importOwner() === id();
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
  const intervals = (): MenuItem[] => {
    const now = props.of.interval ?? null;
    const own = INTERVALS.some((i) => i.value === now) ? [] : [{ value: now, label: intervalOf(props.of) }];
    return [...INTERVALS, ...own].map(({ value, label }) => ({
      label,
      checked: value === now,
      onSelect: () => run(() => Subscriptions.setInterval(id(), value)),
    }));
  };
  const actions = (): MenuItem[] => [
    {
      label: t("common.edit"),
      disabled: isEdited(),
      onSelect: () => void edit.open({ id: id(), of: props.of.name, name: props.of.name, added: "" }),
    },
    ...(props.of.manual
      ? []
      : [
          { label: t("subscriptionsPage.interval"), submenu: intervals() },
          { label: t("codes.show"), onSelect: () => showSubscriptionCode(id(), props.of.name) },
        ]),
    ...(props.of.broughtIn
      ? [
          {
            label: t("subscriptionsPage.importAgain"),
            disabled: importing() !== null,
            onSelect: () => void lookInto(id()),
          },
        ]
      : []),
    { type: "separator" },
    { label: t("common.remove"), destructive: true, onSelect: () => void remove() },
  ];
  return (
    <Frame class="gap-3 p-4">
      <View class="flex-row items-center gap-2">
        <Switch
          testID={`enable-${props.of.name}`}
          accessibilityLabel={t("subscriptionsPage.enableOf", { name: props.of.name })}
          checked={props.of.enabled}
          disabled={working()}
          onChange={({ checked }) => run(() => Subscriptions.setEnabled(id(), checked))}
        />
        <Baseline class="flex-1 gap-2">
          <Label kind="title" class="ps-1">
            {props.of.name}
          </Label>
          <Label kind="detail" class="flex-1 truncate">
            {props.of.manual ? t("subscriptionsPage.manual") : props.of.host}
          </Label>
        </Baseline>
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
      <If when={isEdited()}>
        <EditForm of={props.of} />
      </If>
      <If when={allowance(props.of) || props.of.notices.length || newsOf(props.of)}>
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
      </If>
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
      <If when={importOwner() === props.of.id && !report()}>
        <Problem text={importProblem()} />
      </If>
      <View class="flex-row items-center gap-1">
        <Label kind="note" class="flex-1">
          {isLooking() && !hasExtras() ? t("subscriptionsPage.reading") : details(props.of)}
        </Label>
        <If when={hasExtras()}>
          <Button
            testID={`extras-${props.of.name}`}
            variant="ghost"
            size="sm"
            label={t("subscriptionsPage.comesWith", { rules: counted("rule", props.of.rules) })}
            busy={isLooking()}
            disabled={importing() !== null}
            onPress={() => void lookInto(id())}
          />
        </If>
        <Button
          testID={`nodes-${props.of.name}`}
          variant="ghost"
          size="sm"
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
        <NodeList of={props.of} disabled={working()} onRemove={removeNode} />
      </If>
    </Frame>
  );
}

/** Fewer rules than this only say where everything goes. */
const FEW_RULES = 2;

/** More nodes than this are searched. */
const MANY_NODES = 8;

/** Its nodes, those in use first. */
function NodeList(props: { of: Subscription; disabled: boolean; onRemove: (index: number, name: string) => void }) {
  const search = signal("");
  const shown = () => {
    const all = props.of.nodes.map((node, index) => ({ node, index }));
    const found = all.filter(({ node }) => matches(`${node.name} ${node.protocol} ${node.issue ?? ""}`, search()));
    const isOut = ({ node }: { node: Node }) => Number(node.hidden || node.issue != null);
    return found.sort((a, b) => isOut(a) - isOut(b));
  };
  /** The keys of those found that can be hidden, or shown again when all are hidden. */
  const those = () => {
    if (!search().trim() || props.of.manual) return { keys: [], hidden: true };
    const nodes = shown().flatMap(({ node }) => (node.key == null ? [] : [node]));
    const inUse = nodes.filter((n) => !n.hidden);
    return { keys: (inUse.length ? inUse : nodes).map((n) => n.key!), hidden: inUse.length > 0 };
  };
  return (
    <View class="gap-2">
      <If when={props.of.nodes.length > MANY_NODES}>
        <View class="flex-row items-center gap-2">
          <TextField
            testID={`search-nodes-${props.of.name}`}
            class="flex-1"
            accessibilityLabel={t("subscriptionsPage.searchNodes")}
            placeholder={t("subscriptionsPage.searchNodes")}
            value={search()}
            onChange={({ value }) => search.set(value)}
          />
          <If when={those().keys.length}>
            <Button
              testID={`hide-found-${props.of.name}`}
              label={t(those().hidden ? "subscriptionsPage.hideFound" : "subscriptionsPage.showFound", {
                nodes: counted("node", those().keys.length),
              })}
              disabled={props.disabled}
              onPress={() => void hideNodes(props.of.id, those().keys, those().hidden)}
            />
          </If>
        </View>
      </If>
      <If when={!shown().length && search()}>
        <Label kind="detail">{t("subscriptionsPage.noNodes")}</Label>
      </If>
      <Columns>
        <Each of={shown()} key={(n: { node: Node; index: number }) => n.index}>
          {(entry) => (
            <NodeRow
              of={entry().node}
              disabled={props.disabled}
              onRemove={props.of.manual ? () => props.onRemove(entry().index, entry().node.name) : undefined}
              onHide={
                // One put in by hand is removed here, not hidden; the Nodes page hides those too.
                entry().node.key != null && (!props.of.manual || entry().node.hidden)
                  ? () => void hideNodes(props.of.id, [entry().node.key!], !entry().node.hidden)
                  : undefined
              }
            />
          )}
        </Each>
      </Columns>
    </View>
  );
}

/** `added` is a new address, or links of more nodes. */
/** The lines of a text that another does not have. */
function linesBeyond(text: string, other: string): string {
  const known = other.split("\n");
  return text
    .split("\n")
    .filter((line) => !known.includes(line))
    .join("\n");
}

interface Edit {
  id: string;
  /** The name it has. */
  of: string;
  name: string;
  added: string;
}

function EditForm(props: { of: Subscription }) {
  const now = () => edit.now() ?? { name: "", added: "" };
  onEscape(() => void edit.leave());
  const working = () => busy().includes(props.of.id);
  const save = () => {
    const { id, manual } = props.of;
    const change = async ({ name, added }: Edit) => {
      await Subscriptions.edit(id, name, manual ? null : added || null);
      if (manual && added.trim()) await Subscriptions.addNodes(id, added);
    };
    // The nodes that were sent would come in once more.
    const after = (sent: Edit, { added }: Edit) => ({
      of: sent.name,
      added: manual ? linesBeyond(added, sent.added) : added,
    });
    void edit.save((sent) => act(id, () => change(sent)), after);
  };
  return (
    <View class="flex-row items-start gap-2">
      <TextField
        testID="edit-name"
        class="w-40"
        accessibilityLabel={t("subscriptionsPage.name")}
        placeholder={t("subscriptionsPage.name")}
        value={now().name}
        onChange={(e) => edit.change({ name: e.value })}
      />
      <If
        when={props.of.manual}
        else={
          <TextField
            testID="edit-url"
            class="flex-1"
            accessibilityLabel={t("subscriptionsPage.link")}
            placeholder={t("subscriptionsPage.newLink")}
            value={now().added}
            onChange={(e) => edit.change({ added: e.value })}
            onSubmit={save}
          />
        }
      >
        <LinksField value={now().added} onChange={(value) => edit.change({ added: value })} />
      </If>
      <Button testID="cancel-edit" label={t("common.cancel")} disabled={working()} onPress={edit.close} />
      <Button testID="save-edit" variant="primary" label={t("common.save")} busy={working()} onPress={save} />
    </View>
  );
}

function NodeRow(props: { of: Node; disabled: boolean; onRemove?: () => void; onHide?: () => void }) {
  const about = () => {
    const { issue, hidden, chain, protocol } = props.of;
    return (
      issue ?? [hidden ? t("subscriptionsPage.hidden") : "", chain.join(" → ") || protocol].filter((p) => p).join(" · ")
    );
  };
  return (
    <View class="flex-row items-center gap-2">
      <View class="min-w-0 flex-1">
        <Clipped text={props.of.name} tone={props.of.hidden || props.of.issue ? "muted" : undefined} />
        <Label kind="note" tone={props.of.issue ? "danger" : undefined}>
          {about()}
        </Label>
      </View>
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
  return t("subscriptionsPage.news", { time: recent(s.news.at), what: what.join(t("common.semicolon")) });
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

const intervalOf = (s: Subscription) =>
  INTERVALS.find((i) => i.value === (s.interval ?? null))?.label ??
  t("subscriptionsPage.everyMinutes", { minutes: s.interval ?? "" });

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
      s.updated == null ? t("subscriptionsPage.never") : t("subscriptionsPage.updated", { time: recent(s.updated) }),
      intervalOf(s),
    );
  return parts.join(" · ");
}
