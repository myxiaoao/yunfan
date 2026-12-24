// The policy groups, and the choice of a member in each.
import { Scroll, signal, Text, View } from "nsh";
import { Button } from "nsh/base";
import type { Group, Member } from "app-native";
import { Action, Empty } from "./controls";
import { delayText } from "./format";
import { groups, select, status, test, testing } from "./kernel";

const FAST_MS = 200;
const SLOW_MS = 500;

/** The groups shown with their members. */
const open = signal<string[]>(["NODE", "PROXY"]);

export function Nodes() {
  return (
    <Scroll class="flex-1">
      <View class="gap-2 px-4 pb-4">
        <If when={!groups().length}>
          <Empty text={status().kind === "running" ? "正在读取策略组" : "启动内核后可以查看和切换节点"} />
        </If>
        <Each of={groups()} key={(g: Group) => g.name}>
          {(group) => <GroupCard group={group()} />}
        </Each>
      </View>
    </Scroll>
  );
}

function GroupCard(props: { group: Group }) {
  const name = () => props.group.name;
  const isOpen = () => open().includes(name());
  const isTesting = () => testing().includes(name());
  const flip = () => open.set(isOpen() ? open().filter((n) => n !== name()) : [...open(), name()]);
  return (
    <View class="rounded-lg border border-border">
      <View class="flex-row items-center gap-3 px-3 py-2">
        <Button testID={`group-${name()}`} onPress={flip} class="flex-1 flex-row items-center gap-3 active:opacity-70">
          <Text class="w-24 font-medium text-foreground">{name()}</Text>
          <Text class="flex-1 text-sm text-muted-foreground truncate">
            {props.group.now + (props.group.selectable ? "" : "（自动）")}
          </Text>
          <Text class="text-sm text-muted-foreground">{isOpen() ? "收起" : `${props.group.members.length} 项`}</Text>
        </Button>
        <Action
          testID={`test-${name()}`}
          label={isTesting() ? "测速中…" : "测速"}
          disabled={isTesting()}
          onPress={() => test(name())}
        />
      </View>
      <If when={isOpen()}>
        <View class="flex-row flex-wrap gap-2 px-3 pb-3">
          <Each of={props.group.members} key={(m: Member) => m.name}>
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
    <Button
      testID={`member-${props.member.name}`}
      selected={props.chosen}
      disabled={props.disabled}
      onPress={props.onPress}
      class={`flex-row items-center gap-3 rounded-md border px-3 py-1.5 active:opacity-70 ${
        props.chosen ? "border-primary bg-secondary" : "border-border"
      }`}
    >
      <Text class="text-sm text-foreground">{props.member.name}</Text>
      <If when={props.member.delay != null}>
        <Text class={`text-xs ${delayColor(props.member.delay ?? 0)}`}>{delayText(props.member.delay ?? 0)}</Text>
      </If>
    </Button>
  );
}

function delayColor(ms: number): string {
  if (ms === 0) return "text-red-600";
  if (ms < FAST_MS) return "text-green-600";
  return ms < SLOW_MS ? "text-amber-600" : "text-red-600";
}
