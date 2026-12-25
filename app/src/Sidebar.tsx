// What stays in sight on every page: whether the traffic goes through a node, which one, and the way to
// the pages.
import { View, windowSize } from "nsh";
import { exitDetail, exitPlace } from "./exits";
import { delayText, rate } from "./format";
import { currentNode, linesOf } from "./groups";
import { mode, modeLabel, MODES, setMode, snapshot, status, statusText, toggle } from "./kernel";
import { openPage, page, PAGES } from "./navigation";
import { checkNetwork } from "./network";
import { attentionOn } from "./reminders";
import { Button, IconButton } from "./ui/button";
import { NavTabs, Switch } from "./ui/choice";
import { Clipped } from "./ui/clipped";
import { Icon, type IconName } from "./ui/icon";
import { Label } from "./ui/label";
import { Select } from "./ui/select";
import { SideBar } from "./ui/title-bar";
import { install, isMissing, updateNote, updating } from "./updates";

/** The window's width that holds the names beside the icons. */
const ROOM_FOR_NAMES = 900;

export const isCompact = () => windowSize().width < ROOM_FOR_NAMES;

export function Sidebar() {
  return (
    <SideBar compact={isCompact()}>
      <If when={isCompact()} else={<State />}>
        <View class="items-center gap-1">
          <Power />
          <Label kind="note" tone={stateTone()} class="text-center">
            {statusText()}
          </Label>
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

const isRunning = () => status().kind === "running";
const stateTone = () => (status().kind === "failed" ? "danger" : isRunning() ? "success" : "muted");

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
      <View class="flex-row items-center gap-2 px-2">
        <Label kind="title" tone={stateTone()} class="flex-1">
          {statusText()}
        </Label>
        <Power />
      </View>
      <If when={isRunning()} else={<Stopped />}>
        <View class="gap-1 px-2">
          <CurrentNode />
          <View class="flex-row gap-3">
            <Speed icon="arrowDown" of={snapshot().downloadRate} label="下载速度" />
            <Speed icon="arrowUp" of={snapshot().uploadRate} label="上传速度" />
          </View>
        </View>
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

function Stopped() {
  return (
    <If
      when={isMissing()}
      else={
        <Label kind="note" class="px-2">
          {status().kind === "starting" ? "正在连接节点" : "软件直接上网，不经过节点"}
        </Label>
      }
    >
      <View class="items-start gap-2 px-2">
        <Label kind="note">{updateNote() || "第一次使用，需要先下载代理内核 sing-box。"}</Label>
        <Button testID="install-kernel" label="下载并安装" busy={updating() !== ""} onPress={install} />
      </View>
    </If>
  );
}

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
