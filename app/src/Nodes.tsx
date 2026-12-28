// The policy groups, and the choice of a member in each.
import { computed, effect, signal, View, windowSize } from "nsh";
import type { Group } from "app-native";
import type { MenuItem } from "nsh/desktop";
import { flaggedName } from "./countries";
import { checkExits, checkingExits, exitsProblem } from "./exits";
import { delayText } from "./format";
import { counted, listed, t } from "./i18n";
import { ALL, groups, mainWay, mode, modeLabel, setMode, status, test } from "./kernel";
import { alikeGroups, decidingGroup, delayOf, hasLocked, kindOfWay, lacksNodes, linesOf, nodeBehind } from "./groups";
import {
  byDelay,
  GroupCard,
  groupActions,
  isTestingAll,
  isWanted,
  place,
  places,
  placeWanted,
  ROOM_FOR_TESTS,
  search,
  wanted,
} from "./GroupCard";
import { loadHistory } from "./history";
import { openPage, openSettings } from "./navigation";
import { isLoaded, problem } from "./subscriptions";
import { NextStep } from "./NextStep";
import { addNodes, draft, editPolicy, policyProblem, savingPolicy, showGroup, shownGroup } from "./policies";
import { PageBar } from "./PageBar";
import { PolicyEditor } from "./PolicyEditor";
import { targetName } from "./rules";
import { keepLooking } from "./seen";
import { step } from "./steps";
import { Button, Disclosure, Entries, Entry, Option, Options } from "./ui/button";
import { Choices } from "./ui/choice";
import { Clipped } from "./ui/clipped";
import { confirm } from "./ui/dialog";
import { SearchField } from "./ui/field";
import { Baseline, Label } from "./ui/label";
import { Above, Empty, Halves, Page, Problem } from "./ui/layout";
import { popup } from "./ui/list";
import { Dropdown } from "./ui/menu";
import { glide } from "./ui/motion";
import { Notice } from "./ui/notice";
import { WayMark } from "./ui/way";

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

const showAlike = signal(false);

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

export function Nodes() {
  const look = () => {
    if (windowSize().width >= ROOM_FOR_TESTS) void loadHistory().catch(() => {});
  };
  effect(look);
  keepLooking(look, HISTORY_MS);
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
  /** Why a node could not be hidden. What cannot be read is told in the place of the groups. */
  const notDone = () => (isLoaded() ? problem() : "");
  const hasNews = () =>
    step() !== null || mode() !== "rule" || exitsProblem() !== "" || checkingExits() || notDone() !== "";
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
          <Problem text={notDone()} />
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
  const delay = () => delayOf(end());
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

/** Says how much a choice here does, in a mode that leaves the rules out. */
function ModeNotice() {
  const what = () => {
    if (mode() === "direct") return t("nodes.unused");
    if (groups().some((g) => g.name === mainWay())) return t("nodes.onlyMain", { group: mainWay() });
    return t("nodes.allTo", { target: targetName(mainWay()) });
  };
  return (
    <If when={mode() !== "rule"}>
      <Notice
        text={t("nodes.modeNote", {
          mode: modeLabel(),
          what: hasLocked() ? t("nodes.butLocked", { what: what() }) : what(),
        })}
      >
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
