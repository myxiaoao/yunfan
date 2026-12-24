// The policy groups, and the choice of a member in each.
import { computed, signal, Text, View } from "nsh";
import type { Group, Member } from "app-native";
import type { MenuItem } from "nsh/desktop";
import { delayText } from "./format";
import { ALL, groups, select, status, test, tested, testing } from "./kernel";
import { alikeGroups, linesOf, rank } from "./groups";
import { draft, editPolicy, policyProblem, removePolicy, savingPolicy } from "./policies";
import { PolicyEditor } from "./PolicyEditor";
import { targetName } from "./rules";
import { Button, Disclosure, Option } from "./ui/button";
import { Tabs } from "./ui/choice";
import { Clipped } from "./ui/clipped";
import { confirm } from "./ui/dialog";
import { SearchField } from "./ui/field";
import { Icon } from "./ui/icon";
import { Empty, Page, Problem } from "./ui/layout";
import { Dropdown } from "./ui/menu";
import { glide } from "./ui/motion";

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

const wanted = () => search().trim().toLowerCase();
const isWanted = (member: Member) => `${member.name} ${targetName(member.name)}`.toLowerCase().includes(wanted());

const isTestingAll = () => testing().includes(ALL);
const isTesting = (group: string) => isTestingAll() || testing().includes(group);

export function Nodes() {
  // A search is about members, which these would hide.
  const alike = () => (wanted() ? [] : alikeGroups());
  const others = () => groups().filter((g) => !alike().includes(g) && (!wanted() || g.members.some(isWanted)));
  return (
    <Page>
      <If
        when={groups().length}
        else={<Empty text={status().kind === "running" ? "正在读取策略组" : "启动内核后可以查看和切换节点"} />}
      >
        <View class="flex-row items-center gap-2">
          <Tabs
            accessibilityLabel="节点顺序"
            of={ORDERS}
            value={byDelay()}
            onChange={({ value }) => {
              glide();
              byDelay.set(value);
            }}
          />
          <SearchField value={search()} placeholder="搜索节点" onChange={({ value }) => search.set(value)} />
          <Button testID="add-policy" label="新建策略组" onPress={() => editPolicy(null)} />
          <Button
            testID="test-all"
            label={isTestingAll() ? "测速中…" : "全部测速"}
            busy={isTestingAll()}
            onPress={() => test(ALL)}
          />
        </View>
        <Problem text={policyProblem() && !policyProblem()!.inDraft ? policyProblem()!.text : ""} />
        <If when={draft()?.old === null}>
          <PolicyEditor />
        </If>
        <If when={!others().length && wanted()}>
          <Empty text={`没有符合「${search().trim()}」的节点`} />
        </If>
      </If>
      <Each of={others()} key={(g: Group) => g.name}>
        {(group) => <GroupOrEditor group={group()} />}
      </Each>
      <If when={alike().length}>
        <View class="rounded-lg border border-border">
          <View class="flex-row px-3 py-2">
            <Disclosure testID="alike" expanded={showAlike()} onPress={() => showAlike.set(!showAlike())}>
              <Text class="font-medium text-foreground">{`${alike().length} 个策略组使用默认线路`}</Text>
              <Text class="flex-1 text-sm text-muted-foreground truncate">
                {alike()
                  .map((g) => g.name)
                  .join("、")}
              </Text>
              <Text class="text-sm text-muted-foreground">{showAlike() ? "收起" : "展开"}</Text>
            </Disclosure>
          </View>
        </View>
        <If when={showAlike()}>
          <Each of={alike()} key={(g: Group) => g.name}>
            {(group) => <GroupOrEditor group={group()} />}
          </Each>
        </If>
      </If>
      <If when={groups().length}>
        <Text class="px-1 text-xs text-muted-foreground">
          切换节点或模式时，经过它的连接会断开，软件一般会自动重新连接
        </Text>
      </If>
    </Page>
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
  const isOpen = () => wanted() !== "" || open().includes(name());
  const actions = (): MenuItem[] => [
    { label: "编辑策略组", onSelect: () => void editPolicy(name()) },
    { type: "separator" },
    { label: "删除…", destructive: true, onSelect: () => void remove(name()) },
  ];
  const flip = () => open.set(isOpen() ? open().filter((n) => n !== name()) : [...open(), name()]);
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
  const showAll = signal(false);
  /** The one in use is always among them. */
  const shown = () => {
    if (showAll() || members().length <= FEW) return members();
    const few = members().slice(0, FEW);
    const now = members().find((m) => m.name === props.group.now);
    return now && !few.includes(now) ? [now, ...few.slice(0, -1)] : few;
  };
  return (
    <View class="rounded-lg border border-border">
      <View class="flex-row items-center gap-3 px-3 py-2">
        <Disclosure testID={`group-${name()}`} expanded={isOpen()} onPress={flip}>
          <Text class="w-24 font-medium text-foreground">{name()}</Text>
          <Text class="flex-1 text-sm text-muted-foreground truncate">
            {targetName(props.group.now) + (props.group.selectable ? "" : "（自动）")}
          </Text>
          <Text class="text-sm text-muted-foreground">{isOpen() ? "收起" : `${props.group.members.length} 项`}</Text>
        </Disclosure>
        <Button
          testID={`test-${name()}`}
          label={isTesting(name()) ? "测速中…" : "测速"}
          busy={isTesting(name())}
          onPress={() => test(name())}
        />
        <Dropdown
          testID={`policy-more-${name()}`}
          accessibilityLabel={`${name()} 的更多操作`}
          quiet
          disabled={savingPolicy()}
          items={actions()}
        />
      </View>
      <If when={isOpen()}>
        <View class="gap-2 px-3 pb-3">
          <View class="grid grid-cols-[repeat(auto-fill,minmax(210px,1fr))] gap-2">
            <Each of={shown()} key={(m: Member) => m.name}>
              {(member) => (
                <MemberCard
                  member={member()}
                  chosen={member().name === props.group.now}
                  disabled={!props.group.selectable}
                  onPress={() => select(name(), member().name)}
                />
              )}
            </Each>
          </View>
          <If when={members().length > shown().length}>
            <View class="flex-row">
              <Button
                testID={`all-${name()}`}
                label={`显示全部 ${members().length} 个`}
                onPress={() => showAll.set(true)}
              />
            </View>
          </If>
        </View>
      </If>
    </View>
  );
}

function MemberCard(props: { member: Member; chosen: boolean; disabled: boolean; onPress: () => void }) {
  const lines = () => linesOf(props.member.name);
  return (
    <Option
      card
      testID={`member-${props.member.name}`}
      selected={props.chosen}
      disabled={props.disabled}
      onPress={props.onPress}
    >
      <View class="flex-row items-center gap-2">
        <Clipped
          class={`flex-1 text-sm ${props.member.delay === 0 ? "text-muted-foreground" : "text-foreground"}`}
          text={lines().title}
        />
        <If when={props.chosen}>
          <Icon name="check" class="tint-foreground" />
        </If>
      </View>
      <View class="flex-row items-center gap-2">
        <Clipped class="flex-1 text-xs text-muted-foreground" text={lines().source} />
        <If when={props.member.delay != null}>
          <Text class={`text-xs tabular-nums ${delayColor(props.member.delay ?? 0)}`}>
            {delayText(props.member.delay ?? 0)}
          </Text>
        </If>
      </View>
    </Option>
  );
}

/** Red is for a node that does not answer: a slow one still works. */
function delayColor(ms: number): string {
  if (ms === 0) return "text-destructive";
  if (ms < FAST_MS) return "text-success";
  return ms < SLOW_MS ? "text-muted-foreground" : "text-warning";
}
