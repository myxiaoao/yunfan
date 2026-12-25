// What stays in sight on every page: the way to the pages, and at the end whether the traffic goes through
// a node and which one.
import { cleanup, effect, View, windowSize, type JSX } from "nsh";
import type { Member } from "app-native";
import { exitDetail, exitPlace } from "./exits";
import { bytes, delayText, rate } from "./format";
import { currentNode, linesOf } from "./groups";
import {
  isRunning,
  loadMemory,
  memory,
  mode,
  modeLabel,
  MODES,
  restart,
  restarting,
  setMode,
  snapshot,
  status,
  toggle,
} from "./kernel";
import { openPage, page, PAGES } from "./navigation";
import { checkNetwork } from "./network";
import { restartApp } from "./relaunch";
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

/** The window's size that holds the names beside the icons, and all of the state below them. */
const ROOM = { width: 900, height: 590 };

export const isCompact = () => windowSize().width < ROOM.width || windowSize().height < ROOM.height;

export function Sidebar() {
  return (
    <SideBar compact={isCompact()}>
      <NavTabs
        compact={isCompact()}
        accessibilityLabel="页面"
        of={PAGES.map((p) => ({ ...p, testID: `page-${p.value}`, attention: attentionOn(p.value) }))}
        value={page()}
        onChange={({ value }) => openPage(value)}
      />
      <If when={isCompact()} else={<State />}>
        <View class="mt-auto items-center gap-1">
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
    </SideBar>
  );
}

function Power() {
  return (
    <Switch
      testID="toggle"
      accessibilityLabel="代理"
      checked={isRunning() || status().kind === "starting" || restarting()}
      disabled={status().kind === "starting" || restarting() || isMissing()}
      onChange={toggle}
    />
  );
}

/** It stands at the end of the window, so what comes and goes in it would move the switches above: each
 * line has its place also while the kernel does not run. */
function State() {
  const note = () => (isMissing() ? "需要先下载代理内核" : statusNote());
  return (
    <View class="mt-auto gap-3">
      <View class="gap-1 px-2">
        <View class="flex-row items-center gap-2">
          <Label kind="title" tone={statusTone()} class="flex-1">
            {statusText()}
          </Label>
          <Power />
        </View>
        <View class="min-h-15 gap-1">
          <If when={note()}>{(text) => <Label kind="note">{text()}</Label>}</If>
          <If when={isRunning()}>
            <CurrentNode />
            <View class="flex-row gap-3">
              <Speed icon="arrowDown" of={snapshot().downloadRate} label="下载速度" />
              <Speed icon="arrowUp" of={snapshot().uploadRate} label="上传速度" />
            </View>
          </If>
        </View>
      </View>
      <If when={!isMissing()}>
        <View class="gap-2 px-2">
          <Taker id="side-system-proxy" label="系统代理" on={settings().systemProxy} onChange={setSystemProxy} />
          <Taker id="side-tun" label="TUN 模式" on={settings().tun} onChange={setTun} />
        </View>
        <View class="flex-row gap-2">
          <Select
            testID="mode"
            fill
            align="start"
            accessibilityLabel="模式"
            of={MODES.map((m) => ({ value: m.mode, label: m.label }))}
            // Only a kernel that runs knows its mode.
            value={isRunning() ? mode() : ""}
            other={isRunning() ? modeLabel() : "模式"}
            disabled={!isRunning()}
            onChange={({ value }) => void setMode(value)}
          />
          <IconButton
            testID="check-network"
            icon="activity"
            label="检查网络…"
            disabled={!isRunning()}
            onPress={checkNetwork}
          />
        </View>
      </If>
      <Programs />
    </View>
  );
}

const MEMORY_MS = 3000;

/** How much memory the kernel and the app take, and starting each of them anew. */
function Programs() {
  effect(() => {
    // Also as the kernel comes and goes.
    isRunning();
    void loadMemory();
  });
  const timer = setInterval(() => void loadMemory(), MEMORY_MS);
  cleanup(() => clearInterval(timer));
  return (
    <View class="border-t border-border pt-2">
      <If when={!isMissing()}>
        <Program name="内核" memory={memory()?.kernel}>
          <IconButton
            quiet
            testID="restart-kernel"
            icon="restart"
            label="重启内核，现有连接会断开"
            busy={restarting()}
            disabled={!isRunning()}
            onPress={() => void restart()}
          />
        </Program>
      </If>
      <Program name="云帆" memory={memory()?.app}>
        <IconButton
          quiet
          testID="restart-app"
          icon="restart"
          label="重启云帆，内核会一起重启"
          onPress={() => void restartApp()}
        />
      </Program>
    </View>
  );
}

function Program(props: { name: string; memory?: number | null; children?: JSX.Element }) {
  const used = () => (props.memory ? `内存 ${bytes(props.memory)}` : "–");
  return (
    <View class="flex-row items-center gap-2 ps-2">
      <Label class="flex-1">{props.name}</Label>
      <Label kind="note" class="tabular-nums">
        {used()}
      </Label>
      {props.children}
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
          <If when={statusNote() ? "" : exitPlace(found().name)}>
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
