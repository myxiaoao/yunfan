// The policy groups, and the choice of a member in each.
import { computed, signal, Text, View } from "nsh";
import type { Group, Member } from "app-native";
import { delayText } from "./format";
import { ALL, groups, select, status, test, testing } from "./kernel";
import { targetName } from "./rules";
import { Button, Disclosure, Option } from "./ui/button";
import { Tabs } from "./ui/choice";
import { Empty, Page } from "./ui/layout";

const FAST_MS = 200;
const SLOW_MS = 500;
/** Fewer groups than this show one by one, though they are all alike. */
const MIN_FOLDED = 3;

const ORDERS = [
  { value: false, label: "默认顺序", testID: "order-default" },
  { value: true, label: "按延迟", testID: "order-delay" },
];

/** The groups shown with their members. */
const open = signal<string[]>(["NODE", "PROXY"]);
const byDelay = signal(true);
const showAlike = signal(false);

const isTestingAll = () => testing().includes(ALL);
const isTesting = (group: string) => isTestingAll() || testing().includes(group);

/** Whether a group is as it came, with its first choice, which is another group: nothing to look at.
 * One that others follow is the place to choose, so it stays. */
function isAlike(group: Group): boolean {
  const followed = groups().some((g) => g.selectable && g.now === group.name);
  const leadsOn = groups().some((g) => g.name === group.now);
  return group.selectable && !followed && leadsOn && group.now === group.members[0]?.name;
}

export function Nodes() {
  const alike = () => {
    const found = groups().filter(isAlike);
    return found.length >= MIN_FOLDED ? found : [];
  };
  const others = () => groups().filter((g) => !alike().includes(g));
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
            onChange={({ value }) => byDelay.set(value)}
          />
          <View class="flex-1" />
          <Button
            testID="test-all"
            label={isTestingAll() ? "测速中…" : "全部测速"}
            busy={isTestingAll()}
            onPress={() => test(ALL)}
          />
        </View>
      </If>
      <Each of={others()} key={(g: Group) => g.name}>
        {(group) => <GroupCard group={group()} />}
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
            {(group) => <GroupCard group={group()} />}
          </Each>
        </If>
      </If>
    </Page>
  );
}

function GroupCard(props: { group: Group }) {
  const name = () => props.group.name;
  const isOpen = () => open().includes(name());
  const flip = () => open.set(isOpen() ? open().filter((n) => n !== name()) : [...open(), name()]);
  /** The names in the order shown, which holds still while the delays come in. */
  const order = computed((before: string[] | undefined) => {
    const members = props.group.members;
    if (before?.length === members.length && isTesting(name())) return before;
    const sorted = byDelay() ? [...members].sort((a, b) => rank(a) - rank(b)) : members;
    return sorted.map((m) => m.name);
  });
  const members = () => order().flatMap((n) => props.group.members.find((m) => m.name === n) ?? []);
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
      </View>
      <If when={isOpen()}>
        <View class="flex-row flex-wrap gap-2 px-3 pb-3">
          <Each of={members()} key={(m: Member) => m.name}>
            {(member) => (
              <MemberButton
                member={member()}
                chosen={member().name === props.group.now}
                disabled={!props.group.selectable}
                onPress={() => select(name(), member().name)}
              />
            )}
          </Each>
        </View>
      </If>
    </View>
  );
}

function MemberButton(props: { member: Member; chosen: boolean; disabled: boolean; onPress: () => void }) {
  return (
    <Option
      testID={`member-${props.member.name}`}
      selected={props.chosen}
      disabled={props.disabled}
      onPress={props.onPress}
    >
      <Text class="text-sm text-foreground">{targetName(props.member.name)}</Text>
      <If when={props.member.delay != null}>
        <Text class={`text-xs tabular-nums ${delayColor(props.member.delay ?? 0)}`}>
          {delayText(props.member.delay ?? 0)}
        </Text>
      </If>
    </Option>
  );
}

/** The fastest first, then those that do not answer, then those that are not tested. */
function rank(member: Member): number {
  if (member.delay == null) return Infinity;
  return member.delay || Number.MAX_SAFE_INTEGER;
}

function delayColor(ms: number): string {
  if (ms === 0) return "text-destructive";
  if (ms < FAST_MS) return "text-success";
  return ms < SLOW_MS ? "text-warning" : "text-destructive";
}
