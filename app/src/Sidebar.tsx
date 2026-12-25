// What stays in sight on every page: whether the traffic goes through a node, which one, and the way to
// the pages.
import { View, windowSize } from "nsh";
import type { Member } from "app-native";
import { exitDetail, exitPlace } from "./exits";
import { delayText, rate } from "./format";
import { currentNode, linesOf } from "./groups";
import { isRunning, mode, modeLabel, MODES, setMode, snapshot, status, toggle } from "./kernel";
import { openPage, page, PAGES } from "./navigation";
import { checkNetwork } from "./network";
import { attentionOn } from "./reminders";
import { changing, setSystemProxy, setTun, settings } from "./settings";
import { statusNote, statusText, statusTone } from "./status";
import { IconButton } from "./ui/button";
import { NavTabs, Switch } from "./ui/choice";
import { Clipped } from "./ui/clipped";
import { Icon, type IconName } from "./ui/icon";
import { Label } from "./ui/label";
import { Select } from "./ui/select";
import { SideBar } from "./ui/title-bar";
import { isMissing } from "./updates";

/** The window's size that holds the names beside the icons, and all of the state above them. */
const ROOM = { width: 900, height: 580 };

export const isCompact = () => windowSize().width < ROOM.width || windowSize().height < ROOM.height;

export function Sidebar() {
  return (
    <SideBar compact={isCompact()}>
      <If when={isCompact()} else={<State />}>
        <View class="items-center gap-1">
          <Power />
          <Label kind="note" tone={statusTone()} class="text-center">
            {statusText()}
          </Label>
          <If when={isRunning() ? currentNode() : null}>
            {(node) => (
              <Clipped
                kind="note"
                class="w-full text-center"
                text={linesOf(node().name).title}
                detail={nodeDetail(node())}
              />
            )}
          </If>
        </View>
      </If>
      <NavTabs
        compact={isCompact()}
        accessibilityLabel="页面"
        of={PAGES.map((p) => ({ ...p, testID: `page-${p.value}`, attention: attentionOn(p.value) }))}
        value={page()}
        onChange={({ value }) => openPage(value)}
      />
    </SideBar>
  );
}

function Power() {
  return (
    <Switch
      testID="toggle"
      accessibilityLabel="代理"
      checked={isRunning() || status().kind === "starting"}
      disabled={status().kind === "starting" || isMissing()}
      onChange={toggle}
    />
  );
}

function State() {
  return (
    <View class="gap-3">
      <View class="gap-1 px-2">
        <View class="flex-row items-center gap-2">
          <Label kind="title" tone={statusTone()} class="flex-1">
            {statusText()}
          </Label>
          <Power />
        </View>
        <If when={isMissing() ? "需要先下载代理内核" : statusNote()}>
          {(note) => <Label kind="note">{note()}</Label>}
        </If>
      </View>
      <If when={isRunning()}>
        <View class="gap-1 px-2">
          <CurrentNode />
          <View class="flex-row gap-3">
            <Speed icon="arrowDown" of={snapshot().downloadRate} label="下载速度" />
            <Speed icon="arrowUp" of={snapshot().uploadRate} label="上传速度" />
          </View>
        </View>
      </If>
      <If when={!isMissing()}>
        <View class="gap-2 px-2">
          <Taker id="side-system-proxy" label="系统代理" on={settings().systemProxy} onChange={setSystemProxy} />
          <Taker id="side-tun" label="TUN 模式" on={settings().tun} onChange={setTun} />
        </View>
      </If>
      <If when={isRunning()}>
        <View class="flex-row gap-2">
          <Select
            testID="mode"
            fill
            align="start"
            accessibilityLabel="模式"
            of={MODES.map((m) => ({ value: m.mode, label: m.label }))}
            value={mode()}
            other={modeLabel()}
            onChange={({ value }) => void setMode(value)}
          />
          <IconButton testID="check-network" icon="activity" label="检查网络…" onPress={checkNetwork} />
        </View>
      </If>
    </View>
  );
}

/** What brings the traffic of other programs here. What it costs is said in the settings. */
function Taker(props: { id: string; label: string; on: boolean; onChange: (on: boolean) => void }) {
  return (
    <View class="flex-row items-center gap-2">
      <Label class="flex-1">{props.label}</Label>
      <Switch
        testID={props.id}
        accessibilityLabel={props.label}
        checked={props.on}
        disabled={changing()}
        onChange={({ checked }) => props.onChange(checked)}
      />
    </View>
  );
}

const nodeDetail = (node: Member) => (node.delay == null ? node.name : `${node.name}  ${delayText(node.delay)}`);

/** The node most of the traffic goes through. */
function CurrentNode() {
  const node = () => currentNode();
  return (
    <If when={node()}>
      {(found) => (
        <View class="gap-1">
          <View class="flex-row items-center gap-2">
            <Clipped class="flex-1" text={linesOf(found().name).title} detail={found().name} />
            <If when={found().delay != null}>
              <Label kind="note" tone={found().delay === 0 ? "danger" : undefined} class="tabular-nums">
                {delayText(found().delay ?? 0)}
              </Label>
            </If>
          </View>
          <If when={exitPlace(found().name)}>
            {(place) => <Clipped kind="note" text={`出口在 ${place()}`} detail={exitDetail(found().name)} />}
          </If>
        </View>
      )}
    </If>
  );
}

function Speed(props: { icon: IconName; of: number; label: string }) {
  return (
    <View class="flex-1 flex-row items-center gap-1" accessibilityLabel={`${props.label} ${rate(props.of)}`}>
      <Icon name={props.icon} size="sm" />
      <Label kind="note" class="tabular-nums">
        {rate(props.of)}
      </Label>
    </View>
  );
}
