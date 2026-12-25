// The policy groups, and the choice of a member in each.
import { cleanup, computed, signal, View, type ViewRef } from "nsh";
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
  bySource,
  decidingGroup,
  isNode,
  lacksNodes,
  linesOf,
  nodeBehind,
  rank,
  type Source,
} from "./groups";
import { openPage } from "./navigation";
import { NextStep } from "./NextStep";
import { addNodes, draft, editPolicy, policyProblem, removePolicy, savingPolicy } from "./policies";
import { PageBar } from "./PageBar";
import { PolicyEditor } from "./PolicyEditor";
import { targetName } from "./rules";
import { matches } from "./search";
import { step } from "./steps";
import { Button, CardsTitle, ChosenMark, Disclosure, Option, Options } from "./ui/button";
import { Choices } from "./ui/choice";
import { Clipped } from "./ui/clipped";
import { confirm } from "./ui/dialog";
import { SearchField } from "./ui/field";
import { Label, type LabelLook } from "./ui/label";
import { Empty, Page, Problem } from "./ui/layout";
import { popup } from "./ui/list";
import { Dropdown } from "./ui/menu";
import { glide } from "./ui/motion";
import { Notice } from "./ui/notice";
import { Card } from "./ui/surface";

const FAST_MS = 200;
const SLOW_MS = 500;
/** The members a group shows until all are asked for. */
const FEW = 60;

const ORDERS = [
  { value: false, label: "默认顺序", testID: "order-default" },
  { value: true, label: "按延迟", testID: "order-delay" },
];

/** The groups shown with their members. */
const open = signal<string[]>(["NODE", "PROXY"]);
const byDelay = signal(true);
const showAlike = signal(false);
const search = signal("");

/** The groups in the page, to scroll to one. */
const cards = new Map<string, ViewRef>();

/** Shows where the node in use is chosen. */
export function openChoice() {
  const group = decidingGroup();
  if (group) {
    search.set("");
    place.set("");
    if (!open().includes(group.name)) open.set([...open(), group.name]);
    if (alikeGroups().includes(group)) showAlike.set(true);
  }
  openPage("nodes");
  // The page may just have come.
  if (group) setTimeout(() => cards.get(group.name)?.reveal({ vertical: "nearest" }));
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
  const found = computed(() => (wanted() ? groups().filter((g) => g.members.some(isWanted)) : groups()));
  /** Folded in a search too, as they mostly hold the same as the others, unless it finds nothing else to
   * choose in. */
  const alike = computed(() => {
    const folded = alikeGroups().filter((g) => found().includes(g));
    const hasOthers = found().some((g) => g.selectable && !folded.includes(g));
    return wanted() && !hasOthers ? [] : folded;
  });
  const others = () => found().filter((g) => !alike().includes(g));
  // One that is being edited would lose them again when that is saved.
  const lacking = () => alike().filter((g) => lacksNodes(g) && draft()?.old !== g.name);
  const more = (): MenuItem[] => [
    { label: "新建策略组…", onSelect: () => void editPolicy(null) },
    {
      label: checkingExits() ? "正在检测出口和服务" : "检测出口和服务",
      disabled: checkingExits(),
      onSelect: () => void checkExits(),
    },
  ];
  return (
    <View class="flex-1">
      <PageBar>
        <If when={groups().length}>
          <Choices
            accessibilityLabel="节点顺序"
            of={ORDERS}
            value={byDelay()}
            onChange={({ value }) => {
              glide();
              byDelay.set(value);
            }}
          />
          <SearchField value={search()} placeholder="搜索节点" onChange={({ value }) => search.set(value)} />
          <Button testID="test-all" label="全部测速" busy={isTestingAll()} onPress={() => test(ALL)} />
          <Dropdown testID="nodes-more" accessibilityLabel="节点页的更多操作" items={more()} />
        </If>
      </PageBar>
      <Page>
        <If when={groups().length} else={<NoNodes />}>
          <NextStep />
          <ModeNotice />
          <Problem text={exitsProblem()} />
          <If when={checkingExits()}>
            <Label kind="note" class="px-1">
              正在检测出口和服务，结果会陆续显示在节点上。
            </Label>
          </If>
          <If when={places().length}>
            <Places />
          </If>
          <Problem text={policyProblem() && !policyProblem()!.inDraft ? policyProblem()!.text : ""} />
          <If when={draft()?.old === null}>
            <PolicyEditor />
          </If>
          <If when={!others().length && wanted()}>
            <Empty
              text={search().trim() ? `没有符合「${search().trim()}」的节点` : "没有从这里出去的节点"}
              onClear={() => {
                search.set("");
                place.set("");
              }}
            />
          </If>
        </If>
        <Each of={others()} key={(g: Group) => g.name}>
          {(group) => <GroupOrEditor group={group()} />}
        </Each>
        <If when={alike().length}>
          <Card class="flex-row items-center gap-3 px-3 py-2">
            <Disclosure
              testID="alike"
              expanded={showAlike()}
              onPress={() => {
                glide();
                showAlike.set(!showAlike());
              }}
            >
              <Label kind="title">{`${alike().length} 个策略组使用默认线路`}</Label>
              <Label kind="detail" class="flex-1 truncate">
                {alike()
                  .map((g) => g.name)
                  .join("、")}
              </Label>
            </Disclosure>
            <If when={lacking().length}>
              <Button
                testID="add-nodes-to-all"
                label="全部加入节点…"
                busy={isAddingToAll()}
                disabled={savingPolicy()}
                onPress={() => void addToAll(lacking().map((g) => g.name))}
              />
            </If>
          </Card>
          <If when={showAlike()}>
            <Each of={alike()} key={(g: Group) => g.name}>
              {(group) => <GroupOrEditor group={group()} />}
            </Each>
          </If>
        </If>
        <If when={groups().length}>
          <Label kind="note" class="px-1">
            切换节点或模式时，经过它的连接会断开，软件一般会自动重新连接。
          </Label>
        </If>
      </Page>
    </View>
  );
}

/** Says how much a choice here does, in a mode that leaves the rules out. */
function ModeNotice() {
  const what = () => {
    if (mode() === "direct") return "选择的节点暂时不起作用";
    if (groups().some((g) => g.name === mainWay())) return `只有 ${mainWay()} 的选择起作用，其他策略组暂时不用`;
    return `全部流量走${targetName(mainWay())}，策略组暂时不用`;
  };
  return (
    <If when={mode() !== "rule"}>
      <Notice text={`现在是「${modeLabel()}」，${what()}。`}>
        <Button testID="back-to-rules" label="改回按规则" onPress={() => void setMode("rule")} />
      </Notice>
    </If>
  );
}

/** The countries nodes come out in, to show those of one. */
function Places() {
  const all = () => [{ country: "", count: 0 }, ...places()];
  return (
    <Options accessibilityLabel="出口国家">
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
            <Label>{p().country ? flaggedName(p().country) : "全部出口"}</Label>
            <If when={p().count}>
              <Label kind="note" class="tabular-nums">
                {String(p().count)}
              </Label>
            </If>
          </Option>
        )}
      </Each>
    </Options>
  );
}

/** Before there is a group. What went wrong is told above. */
function NoNodes() {
  return (
    <If when={step()} else={<Empty text={status().kind === "failed" ? "" : "正在读取策略组"} />}>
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
    title: `给 ${names.length} 个策略组加入全部节点？`,
    description:
      "每个策略组都能直接选节点，现在的选择不变。现有连接会断开一次。不想要时，可以在各自的“编辑策略组…”里关掉“包含节点”。",
    action: "加入节点",
  });
  if (!goOn) return;
  isAddingToAll.set(true);
  if (await addNodes(names)) showAlike.set(true);
  isAddingToAll.set(false);
}

async function remove(name: string) {
  const goOn = await confirm({
    title: `删除策略组「${name}」？`,
    description: "其中的节点还在，只是少了这个策略组。之后可以在设置的“备份”中恢复。",
    action: "删除",
  });
  if (goOn) await removePolicy(name);
}

function GroupCard(props: { group: Group }) {
  const name = () => props.group.name;
  const automatic = () => {
    if (props.group.bySpeed) return "（下载最快）";
    return props.group.selectable ? "" : "（自动）";
  };
  /** What is chosen, and the node that comes to when it is another group. */
  const leadsTo = () => {
    const { now } = props.group;
    const node = nodeBehind(now);
    return node === now ? targetName(now) : `${now} → ${linesOf(node).title}`;
  };
  cleanup(() => cards.delete(name()));
  const isOpen = () => wanted() !== "" || open().includes(name());
  const actions = (): MenuItem[] => [
    { label: "编辑策略组…", onSelect: () => void editPolicy(name()) },
    { type: "separator" },
    { label: "删除…", destructive: true, onSelect: () => void remove(name()) },
  ];
  const flip = () => {
    glide();
    open.set(isOpen() ? open().filter((n) => n !== name()) : [...open(), name()]);
  };
  /** The names in the order shown. It holds still under the pointer: delays also change by themselves,
   * and only a test the user sees, another order or other members sort again. */
  const order = computed((before: { basis: string; names: string[] } | undefined) => {
    const members = props.group.members;
    const basis = JSON.stringify([byDelay(), tested(), members.map((m) => m.name)]);
    if (before?.basis === basis) return before;
    const sorted = byDelay() ? [...members].sort((a, b) => rank(a) - rank(b)) : members;
    return { basis, names: sorted.map((m) => m.name) };
  });
  const members = computed(() => {
    const byName = new Map(props.group.members.map((m) => [m.name, m]));
    return order()
      .names.flatMap((n) => byName.get(n) ?? [])
      .filter(isWanted);
  });
  const isAdding = signal(false);
  const add = async () => {
    isAdding.set(true);
    await addNodes([name()]);
    isAdding.set(false);
  };
  const showAll = signal(false);
  /** The one in use is always among them. */
  const shown = () => {
    if (showAll() || members().length <= FEW) return members();
    const few = members().slice(0, FEW);
    const now = members().find((m) => m.name === props.group.now);
    // At its place after them, so the choice of another moves no more than this one.
    return now && !few.includes(now) ? [...few.slice(0, -1), now] : few;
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
    <Card ref={(ref) => cards.set(name(), ref)}>
      <View class="flex-row items-center gap-3 px-3 py-2" onContextMenu={popup(actions)}>
        <Disclosure testID={`group-${name()}`} expanded={isOpen()} onPress={flip}>
          <Clipped kind="title" class="w-36" text={name()} />
          <Label kind="detail" class="flex-1 truncate">
            {leadsTo() + automatic()}
          </Label>
          <Label kind="note" class="tabular-nums">
            {`${props.group.members.length} 项`}
          </Label>
        </Disclosure>
        <Button
          testID={`test-${name()}`}
          label="测速"
          accessibilityLabel={`${name()} 测速`}
          busy={isTesting(name())}
          onPress={() => test(name())}
        />
        <Dropdown
          testID={`policy-more-${name()}`}
          accessibilityLabel={`${name()} 的更多操作`}
          disabled={savingPolicy()}
          items={actions()}
        />
      </View>
      <If when={isOpen()}>
        <View class="gap-2 px-3 pb-3">
          <If when={mode() === "rule" && name() === mainWay()}>
            <Label kind="note">默认的线路：没有命中规则的流量都从这里走。</Label>
          </If>
          <Options cards accessibilityLabel={`${name()} 的线路`} disabled={!props.group.selectable}>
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
                        {`${about().get(source().name)?.count ?? 0} 个`}
                      </Label>
                      <If when={shared()}>{(exit) => <Clipped kind="note" class="flex-1" text={exit()} />}</If>
                    </CardsTitle>
                    <Each of={source().nodes} key={(m: Member) => m.name}>
                      {(member) =>
                        memberCard(
                          member,
                          () => (shared() ? "" : exitLine(member().name)),
                          () => [source().name, shared()].filter((l) => l !== "").join("，"),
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
                label="选具体节点"
                accessibilityLabel={`${name()} 选具体节点`}
                busy={isAdding()}
                disabled={savingPolicy()}
                onPress={add}
              />
              <Label kind="note" class="flex-1">
                在这里列出全部节点，现在的选择不变。现有连接会断开一次。
              </Label>
            </View>
          </If>
          <If when={members().length > shown().length}>
            <View class="flex-row">
              <Button
                testID={`all-${name()}`}
                label={`显示全部 ${members().length} 个`}
                onPress={() => {
                  glide();
                  showAll.set(true);
                }}
              />
            </View>
          </If>
        </View>
      </If>
    </Card>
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
  const actions = (): MenuItem[] => [{ label: "测速", onSelect: () => void testNode(props.member.name) }];
  return (
    <Option
      card
      testID={`member-${props.member.name}`}
      accessibilityDescription={props.under}
      onContextMenu={isNode(props.member) ? popup(actions) : undefined}
      selected={props.chosen}
      onPress={props.onPress}
    >
      <View class="flex-row items-center gap-2">
        <Clipped
          kind={props.member.delay === 0 ? "detail" : "body"}
          class="flex-1"
          text={linesOf(props.member.name).title}
          detail={detail()}
        />
        <If when={props.chosen}>
          <ChosenMark />
        </If>
        <If when={testing().includes(props.member.name)}>
          <Label kind="note">测速中</Label>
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
          {`下载 ${rate(props.speed ?? 0)}`}
        </Label>
      </If>
    </Option>
  );
}

/** Red is for a node that does not answer: a slow one still works. */
function delayTone(ms: number): LabelLook["tone"] {
  if (ms === 0) return "danger";
  if (ms < FAST_MS) return "success";
  return ms < SLOW_MS ? "muted" : "warning";
}
