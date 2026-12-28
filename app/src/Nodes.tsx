// The policy groups, and the choice of a member in each.
import { cleanup, computed, signal, View, windowSize } from "nsh";
import type { Group, Member } from "app-native";
import type { MenuItem } from "nsh/desktop";
import { flaggedName } from "./countries";
import {
  checkExits,
  checkingExits,
  exitCountries,
  exitCountry,
  exitDetail,
  exitLine,
  exitsProblem,
  exitWords,
  sharedExit,
} from "./exits";
import { delayText, rate } from "./format";
import { clauses, counted, listed, t } from "./i18n";
import {
  ALL,
  groups,
  mainWay,
  mode,
  modeLabel,
  select,
  setMode,
  status,
  test,
  tested,
  testing,
  testNode,
} from "./kernel";
import {
  alikeGroups,
  arrange,
  bySource,
  decidingGroup,
  isNode,
  kindOfWay,
  lacksNodes,
  linesOf,
  nodeBehind,
  orderOf,
  type Order,
  type Source,
} from "./groups";
import { loadHistory, testsInWords, testsOf } from "./history";
import { openPage, openSettings } from "./navigation";
import { showNodeCode } from "./codes";
import { hideNode, isLoaded, problem } from "./subscriptions";
import { NextStep } from "./NextStep";
import {
  addNodes,
  draft,
  editPolicy,
  policyProblem,
  removePolicy,
  savingPolicy,
  showGroup,
  shownGroup,
} from "./policies";
import { PageBar } from "./PageBar";
import { PolicyEditor } from "./PolicyEditor";
import { targetName } from "./rules";
import { matches } from "./search";
import { settings } from "./settings";
import { step } from "./steps";
import { Button, CardsTitle, ChosenMark, Disclosure, Entries, Entry, Option, Options } from "./ui/button";
import { Marks } from "./ui/chart";
import { Choices } from "./ui/choice";
import { Clipped } from "./ui/clipped";
import { confirm } from "./ui/dialog";
import { SearchField } from "./ui/field";
import { Baseline, Label, type LabelLook } from "./ui/label";
import { Above, Empty, Halves, Page, Problem } from "./ui/layout";
import { popup } from "./ui/list";
import { Dropdown } from "./ui/menu";
import { glide } from "./ui/motion";
import { Notice } from "./ui/notice";
import { WayMark } from "./ui/way";

/** Below the first a node is fast, and above the second it is slow. To connect takes a few answers more. */
const limits = () => (settings().delayConnects ? { fast: 500, slow: 1200 } : { fast: 200, slow: 500 });
/** The width of the window that holds the last tests beside a name. */
const ROOM_FOR_TESTS = 1240;
const HISTORY_MS = 5000;

const ORDERS = [
  {
    value: false,
    get label() {
      return t("nodes.defaultOrder");
    },
    testID: "order-default",
  },
  {
    value: true,
    get label() {
      return t("nodes.byDelay");
    },
    testID: "order-delay",
  },
];

const byDelay = signal(true);
const showAlike = signal(false);
const search = signal("");

/** Shows where the node in use is chosen. */
export function openChoice() {
  const group = decidingGroup();
  if (group) {
    search.set("");
    place.set("");
    showGroup(group.name);
    if (alikeGroups().includes(group)) showAlike.set(true);
  }
  openPage("nodes");
}

/** The country the nodes shown come out in, or empty for all. */
const place = signal("");
/** Those to choose from: with one there is nothing to choose. */
const places = () => (exitCountries().length > 1 ? exitCountries() : []);
/** Not one that no node comes out in any more. */
const placeWanted = () => (places().some((p) => p.country === place()) ? place() : "");

const wanted = () => search().trim() || placeWanted();
const isWanted = (member: Member) =>
  matches(`${member.name} ${targetName(member.name)} ${exitWords(member.name)}`, search()) &&
  (!placeWanted() || exitCountry(member.name) === placeWanted());

const isTestingAll = () => testing().includes(ALL);
const isTesting = (group: string) => isTestingAll() || testing().includes(group);

export function Nodes() {
  const look = () => void loadHistory().catch(() => {});
  look();
  const timer = setInterval(look, HISTORY_MS);
  cleanup(() => clearInterval(timer));
  const found = computed(() => (wanted() ? groups().filter((g) => g.members.some(isWanted)) : groups()));
  /** Folded in a search too, as they mostly hold the same as the others, unless it finds nothing else to
   * choose in. */
  const alike = computed(() => {
    const folded = alikeGroups().filter((g) => found().includes(g));
    const hasOthers = found().some((g) => g.selectable && !folded.includes(g));
    return wanted() && !hasOthers ? [] : folded;
  });
  const others = () => found().filter((g) => !alike().includes(g));
  /** The one in full: what was chosen, as long as it is there and has what is looked for. */
  const shown = () =>
    found().find((g) => g.name === shownGroup()) ??
    (shownGroup() ? undefined : found().find((g) => g === decidingGroup())) ??
    others()[0] ??
    found()[0];
  const more = (): MenuItem[] => [
    { label: t("nodes.newGroup"), onSelect: () => void editPolicy(null) },
    {
      label: checkingExits() ? t("nodes.checking") : t("nodes.check"),
      disabled: checkingExits(),
      onSelect: () => void checkExits(),
    },
  ];
  const hasNews = () => step() !== null || mode() !== "rule" || exitsProblem() !== "" || checkingExits();
  const isFailed = () => !!policyProblem() && !policyProblem()!.inDraft;
  return (
    <View class="flex-1">
      <PageBar
        title={t("page.nodes")}
        about={groups().length ? counted("policyGroup", groups().length) : ""}
        below={
          groups().length ? (
            <>
              <Choices
                accessibilityLabel={t("nodes.order")}
                of={ORDERS}
                value={byDelay()}
                onChange={({ value }) => {
                  glide();
                  byDelay.set(value);
                }}
              />
              <SearchField
                value={search()}
                placeholder={t("nodes.search")}
                onChange={({ value }) => search.set(value)}
              />
            </>
          ) : undefined
        }
      >
        <If when={groups().length}>
          <Button testID="test-all" label={t("nodes.testAll")} busy={isTestingAll()} onPress={() => test(ALL)} />
          <Dropdown testID="nodes-more" accessibilityLabel={t("nodes.more")} items={more()} />
        </If>
      </PageBar>
      <If
        when={groups().length}
        else={
          <Page>
            <NoNodes />
          </Page>
        }
      >
        <Above when={hasNews() || isFailed() || places().length > 0}>
          <NextStep />
          <ModeNotice />
          <Problem text={exitsProblem()} />
          <If when={checkingExits()}>
            <Label kind="note">{t("nodes.checkingDetail")}</Label>
          </If>
          <Problem text={isFailed() ? policyProblem()!.text : ""} />
          <If when={places().length}>
            <Places />
          </If>
        </Above>
        <Halves list={<GroupList of={others()} alike={alike()} shown={shown()?.name ?? ""} />}>
          <If when={draft()?.old === null}>
            <PolicyEditor />
          </If>
          <If
            when={shown()?.name}
            else={
              <Empty
                text={search().trim() ? t("nodes.noMatch", { text: search().trim() }) : t("nodes.noneHere")}
                onClear={() => {
                  search.set("");
                  place.set("");
                }}
              />
            }
          >
            {/* One for each, so what was unfolded in one is not in the next. */}
            <Each of={[shown()!].filter(Boolean)} key={(g: Group) => g.name}>
              {(group) => <GroupOrEditor group={group()} />}
            </Each>
          </If>
          <Label kind="note">{t("nodes.switching")}</Label>
        </Halves>
      </If>
    </View>
  );
}

/** The groups, each with what it leads to. Those that are all as they came stand folded at the end. */
function GroupList(props: { of: Group[]; alike: Group[]; shown: string }) {
  // One that is being edited would lose them again when that is saved.
  const lacking = () => props.alike.filter((g) => lacksNodes(g) && draft()?.old !== g.name);
  const entries = (of: Group[]) => (
    <Entries accessibilityLabel={t("nodes.groups")}>
      <Each of={of} key={(g: Group) => g.name}>
        {(group) => <GroupEntry of={group()} selected={props.shown === group().name} />}
      </Each>
    </Entries>
  );
  return (
    <>
      {entries(props.of)}
      <If when={props.alike.length}>
        <View class="gap-1 pt-2">
          <View class="flex-row px-1">
            <Disclosure
              testID="alike"
              expanded={showAlike()}
              onPress={() => {
                glide();
                showAlike.set(!showAlike());
              }}
            >
              <Clipped
                kind="note"
                class="flex-1"
                text={t("nodes.alike", { groups: counted("policyGroup", props.alike.length) })}
                detail={listed(props.alike.map((g) => g.name))}
              />
            </Disclosure>
          </View>
          <If when={lacking().length}>
            <Button
              testID="add-nodes-to-all"
              size="sm"
              label={t("nodes.addAll")}
              busy={isAddingToAll()}
              disabled={savingPolicy()}
              onPress={() => void addToAll(lacking().map((g) => g.name))}
            />
          </If>
          <If when={showAlike()}>{entries(props.alike)}</If>
        </View>
      </If>
    </>
  );
}

function GroupEntry(props: { of: Group; selected: boolean }) {
  const end = () => nodeBehind(props.of.now);
  const delay = () =>
    groups()
      .flatMap((g) => g.members)
      .find((m) => m.name === end() && m.delay != null)?.delay;
  return (
    <Entry
      testID={`group-${props.of.name}`}
      selected={props.selected}
      onContextMenu={popup(() => groupActions(props.of.name))}
      onPress={() => showGroup(props.of.name)}
    >
      <Clipped kind="heading" text={props.of.name} />
      <View class="flex-row items-center gap-1.5">
        <WayMark of={kindOfWay(end())} />
        <Clipped kind="note" class="min-w-0 flex-1" text={linesOf(end()).title} />
        <If when={delay() != null}>
          <Label kind="note" tone={delay() === 0 ? "danger" : undefined} class="tabular-nums">
            {delayText(delay() ?? 0)}
          </Label>
        </If>
      </View>
    </Entry>
  );
}

const groupActions = (name: string): MenuItem[] => [
  { label: t("nodes.editGroup"), onSelect: () => void editPolicy(name) },
  { type: "separator" },
  { label: t("common.remove"), destructive: true, onSelect: () => void remove(name) },
];

/** Says how much a choice here does, in a mode that leaves the rules out. */
function ModeNotice() {
  const what = () => {
    if (mode() === "direct") return t("nodes.unused");
    if (groups().some((g) => g.name === mainWay())) return t("nodes.onlyMain", { group: mainWay() });
    return t("nodes.allTo", { target: targetName(mainWay()) });
  };
  return (
    <If when={mode() !== "rule"}>
      <Notice text={t("nodes.modeNote", { mode: modeLabel(), what: what() })}>
        <Button testID="back-to-rules" label={t("nodes.backToRules")} onPress={() => void setMode("rule")} />
      </Notice>
    </If>
  );
}

/** The countries nodes come out in, to show those of one. */
function Places() {
  const all = () => [{ country: "", count: 0 }, ...places()];
  return (
    <Options accessibilityLabel={t("nodes.country")}>
      <Each of={all()} key={(p: { country: string; count: number }) => p.country}>
        {(p) => (
          <Option
            testID={`place-${p().country || "all"}`}
            selected={placeWanted() === p().country}
            onPress={() => {
              glide();
              place.set(p().country);
            }}
          >
            <Baseline class="gap-3">
              <Label>{p().country ? flaggedName(p().country) : t("nodes.allExits")}</Label>
              <If when={p().count}>
                <Label kind="note" class="tabular-nums">
                  {String(p().count)}
                </Label>
              </If>
            </Baseline>
          </Option>
        )}
      </Each>
    </Options>
  );
}

/** For the groups, or for the user to do something about what cannot be read. */
function Waiting() {
  const isUnread = () => !isLoaded() && problem() !== "";
  const text = () => (isUnread() ? problem() : t(status().kind === "failed" ? "nextStep.start" : "nodes.loading"));
  return (
    <Empty text={text()}>
      <If when={isUnread()}>
        <Button
          testID="open-backups"
          label={t("nodes.openBackups")}
          onPress={() => openSettings("tools", "settingsPage.data")}
        />
      </If>
    </Empty>
  );
}

/** Before there is a group. What went wrong is told above. */
function NoNodes() {
  return (
    <If when={step()} else={<Waiting />}>
      <NextStep />
    </If>
  );
}

/** A group, or in its place what changes it. */
function GroupOrEditor(props: { group: Group }) {
  return (
    <If when={draft()?.old === props.group.name} else={<GroupCard group={props.group} />}>
      <PolicyEditor />
    </If>
  );
}

const isAddingToAll = signal(false);

/** One change for all of them, as each would end all connections. */
async function addToAll(names: string[]) {
  const goOn = await confirm({
    title: t("nodes.askAddAll", { groups: counted("policyGroup", names.length) }),
    description: t("nodes.askAddAllDetail"),
    action: t("nodes.addNodes"),
  });
  if (!goOn) return;
  isAddingToAll.set(true);
  if (await addNodes(names)) showAlike.set(true);
  isAddingToAll.set(false);
}

async function remove(name: string) {
  const goOn = await confirm({
    title: t("nodes.askRemove", { name }),
    description: t("nodes.askRemoveDetail"),
    action: t("common.delete"),
  });
  if (goOn) await removePolicy(name);
}

function GroupCard(props: { group: Group }) {
  const name = () => props.group.name;
  const automatic = () => {
    if (props.group.bySpeed) return t("nodes.fastest");
    return props.group.selectable ? "" : t("nodes.automatic");
  };
  const locked = () => (props.group.locked ? t("nodes.locked") : "");
  /** What is chosen, and the node that comes to when it is another group. */
  const leadsTo = () => {
    const { now } = props.group;
    const node = nodeBehind(now);
    return node === now ? targetName(now) : `${now} → ${linesOf(node).title}`;
  };
  /** How its nodes did, all of them and not only those in sight. */
  const summary = () => {
    const nodes = props.group.members.filter(isNode);
    if (!nodes.length) return counted("item", props.group.members.length);
    const answered = nodes.flatMap((n) => (n.delay ? [n.delay] : []));
    return clauses([
      counted("node", nodes.length),
      answered.length ? t("nodes.answering", { count: answered.length }) : "",
      answered.length ? t("nodes.quickest", { delay: delayText(Math.min(...answered)) }) : "",
    ]);
  };
  const order = computed((before: Order | undefined) => orderOf(props.group, byDelay(), tested(), before));
  const showSilent = signal(false);
  const showAll = signal(false);
  const arranged = computed(() =>
    arrange(props.group, order(), {
      fits: isWanted,
      isSearch: search().trim() !== "",
      showSilent: showSilent(),
      showAll: showAll(),
    }),
  );
  const members = () => arranged().all;
  const shown = () => arranged().shown;
  /** Those folded away, which come back as soon as they answer. */
  const silent = () => arranged().silent;
  const isAdding = signal(false);
  const add = async () => {
    isAdding.set(true);
    await addNodes([name()]);
    isAdding.set(false);
  };
  /** Other groups and the direct way. */
  const others = () => shown().filter((m) => !isNode(m));
  const sources = computed(() => bySource(shown()));
  /** How many nodes each subscription has here, and what their exits have in common, to say it once. */
  const about = computed(
    () =>
      new Map(
        bySource(members()).map(({ name, nodes }) => [
          name,
          { count: nodes.length, exit: sharedExit(nodes.map((n) => n.name)) },
        ]),
      ),
  );
  const memberCard = (member: () => Member, note: () => string, under?: () => string) => (
    <MemberCard
      member={member()}
      note={note()}
      under={under?.()}
      speed={props.group.bySpeed ? (member().speed ?? 0) : null}
      chosen={member().name === props.group.now}
      onPress={() => select(name(), member().name)}
    />
  );
  return (
    <View class="gap-3">
      <View class="flex-row items-start gap-3" onContextMenu={popup(() => groupActions(name()))}>
        <View class="min-w-0 flex-1 gap-0.5">
          <Clipped kind="page" text={name()} />
          <Label kind="detail" class="truncate">
            {leadsTo() + automatic() + locked()}
          </Label>
          <Label kind="note" class="tabular-nums">
            {summary()}
          </Label>
        </View>
        <Button
          testID={`test-${name()}`}
          label={t("nodes.test")}
          accessibilityLabel={t("nodes.testOf", { name: name() })}
          busy={isTesting(name())}
          onPress={() => test(name())}
        />
        <Dropdown
          testID={`policy-more-${name()}`}
          accessibilityLabel={t("nodes.moreFor", { name: name() })}
          disabled={savingPolicy()}
          items={groupActions(name())}
        />
      </View>
      <If when={mode() === "rule" && name() === mainWay()}>
        <Label kind="note">{t("nodes.isMain")}</Label>
      </If>
      <Options cards accessibilityLabel={t("nodes.routeOf", { name: name() })} disabled={!props.group.selectable}>
        <Each of={others()} key={(m: Member) => m.name}>
          {(member) => memberCard(member, () => linesOf(member().name).source)}
        </Each>
        <Each of={sources()} key={(s: Source) => s.name}>
          {(source) => {
            const shared = () => about().get(source().name)?.exit ?? "";
            return (
              <>
                <CardsTitle>
                  <Label kind="note" tone="strong">
                    {source().name}
                  </Label>
                  <Label kind="note" class="tabular-nums">
                    {t("nodes.exits", { count: about().get(source().name)?.count ?? 0 })}
                  </Label>
                  <If when={shared()}>{(exit) => <Clipped kind="note" class="flex-1" text={exit()} />}</If>
                </CardsTitle>
                <Each of={source().nodes} key={(m: Member) => m.name}>
                  {(member) =>
                    memberCard(
                      member,
                      () => (shared() ? "" : exitLine(member().name)),
                      () => clauses([source().name, shared()]),
                    )
                  }
                </Each>
              </>
            );
          }}
        </Each>
      </Options>
      <If when={lacksNodes(props.group)}>
        <View class="flex-row items-center gap-3">
          <Button
            testID={`add-nodes-${name()}`}
            label={t("nodes.pick")}
            accessibilityLabel={t("nodes.pickOf", { name: name() })}
            busy={isAdding()}
            disabled={savingPolicy()}
            onPress={add}
          />
          <Label kind="note" class="flex-1">
            {t("nodes.pickDetail")}
          </Label>
        </View>
      </If>
      <If when={members().length > shown().length || silent().length}>
        <View class="flex-row items-center gap-2">
          <If when={members().length > shown().length}>
            <Button
              testID={`all-${name()}`}
              label={t("nodes.showAll", { count: members().length })}
              onPress={() => {
                glide();
                showAll.set(true);
              }}
            />
          </If>
          <If when={silent().length}>
            <Button
              testID={`silent-${name()}`}
              variant="ghost"
              size="sm"
              label={t(showSilent() ? "nodes.foldSilent" : "nodes.showSilent", {
                nodes: counted("node", silent().length),
              })}
              expanded={showSilent()}
              onPress={() => {
                glide();
                showSilent.set(!showSilent());
              }}
            />
          </If>
        </View>
      </If>
    </View>
  );
}

/** `note` is what tells it from the others besides its name, or empty, and `under` what its title says.
 * `speed` is that of a group that goes by it, 0 before it is known. */
function MemberCard(props: {
  member: Member;
  note: string;
  under?: string;
  speed: number | null;
  chosen: boolean;
  onPress: () => void;
}) {
  /** Its name with that of its subscription, and what was found of its exit or where a group leads. */
  const detail = () =>
    [targetName(props.member.name), exitDetail(props.member.name) || props.note].filter((l) => l !== "").join("\n");
  const tests = () => testsOf(props.member.name);
  const actions = (): MenuItem[] => [
    { label: t("nodes.test"), onSelect: () => void testNode(props.member.name) },
    { label: t("codes.show"), onSelect: () => showNodeCode(props.member.name) },
    { type: "separator" },
    { label: t("nodes.hide"), onSelect: () => void hideNode(props.member.name) },
  ];
  return (
    <Option
      card
      testID={`member-${props.member.name}`}
      accessibilityDescription={props.under}
      onContextMenu={isNode(props.member) ? popup(actions) : undefined}
      selected={props.chosen}
      onPress={props.onPress}
    >
      <View class="flex-row items-baseline gap-2">
        <If when={!isNode(props.member)}>
          <View class="self-center">
            <WayMark of={kindOfWay(props.member.name)} />
          </View>
        </If>
        <Clipped
          kind={props.member.delay === 0 ? "detail" : "body"}
          class="flex-1"
          text={linesOf(props.member.name).title}
          detail={detail()}
        />
        <If when={props.chosen}>
          <View class="self-center">
            <ChosenMark />
          </View>
        </If>
        <If when={tests().length && windowSize().width >= ROOM_FOR_TESTS}>
          <View class="self-center">
            <Marks
              of={tests().map((ms) => ({ size: ms ? ms / limits().slow : 1, tone: toneOf(ms) }))}
              hint={testsInWords(tests())}
            />
          </View>
        </If>
        <If when={testing().includes(props.member.name)}>
          <Label kind="note">{t("nodes.testing")}</Label>
        </If>
        <If when={props.member.delay != null && !testing().includes(props.member.name)}>
          <Label kind="note" tone={delayTone(props.member.delay ?? 0)} class="tabular-nums">
            {delayText(props.member.delay ?? 0)}
          </Label>
        </If>
      </View>
      <If when={props.note}>{(note) => <Clipped kind="note" text={note()} detail={detail()} />}</If>
      {/* There before it is known too, or the cards would grow under the pointer. */}
      <If when={props.speed != null}>
        <Label kind="note" class="tabular-nums">
          {t("nodes.speed", { rate: rate(props.speed ?? 0) })}
        </Label>
      </If>
    </Option>
  );
}

/** Red is for a node that does not answer: a slow one still works. */
const delayTone = (ms: number): LabelLook["tone"] => toneOf(ms);
function toneOf(ms: number) {
  if (ms === 0) return "danger";
  if (ms < limits().fast) return "success";
  return ms < limits().slow ? "muted" : "warning";
}
