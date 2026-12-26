// What stays in sight on every page: the way to the pages, and at the end whether the traffic goes through
// a node and which one.
import { cleanup, effect, View, windowSize, type JSX } from "nsh";
import type { Member } from "app-native";
import { exitDetail, exitPlace } from "./exits";
import { bytes, delayText, rate } from "./format";
import { currentNode, linesOf } from "./groups";
import { language, t } from "./i18n";
import {
  groups,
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
import { openChoice } from "./Nodes";
import { IconButton, Tile } from "./ui/button";
import { NavTabs, Switch } from "./ui/choice";
import { Clipped } from "./ui/clipped";
import { Icon, type IconName } from "./ui/icon";
import { Label } from "./ui/label";
import { Scene } from "./ui/scene";
import { Select } from "./ui/select";
import { Card } from "./ui/surface";
import { SideBar } from "./ui/title-bar";
import { isMissing } from "./updates";

/** The window's size that holds the names beside the icons, and all of the state below them. */
const ROOM = { width: 900, height: 590 };

/** The height that has a place for the picture over the state too. */
const PICTURE_HEIGHT = 690;

/** Whether the page shows the same picture, larger. It does not beside a failure. */
const isWelcoming = () => page() === "nodes" && !groups().length && status().kind !== "failed";

export const isCompact = () => windowSize().width < ROOM.width || windowSize().height < ROOM.height;

export function Sidebar() {
  return (
    <SideBar compact={isCompact()}>
      <NavTabs
        compact={isCompact()}
        accessibilityLabel={t("sidebar.pages")}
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
              <Tile
                testID="side-node"
                accessibilityLabel={t("sidebar.switchNode", { node: nodeDetail(node()) })}
                class="w-full"
                onPress={openChoice}
              >
                <Clipped
                  kind="note"
                  class="w-full text-center"
                  text={linesOf(node().name).title}
                  detail={nodeDetail(node())}
                />
              </Tile>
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
      accessibilityLabel={t("sidebar.proxy")}
      checked={isRunning() || status().kind === "starting" || restarting()}
      disabled={status().kind === "starting" || restarting() || isMissing()}
      onChange={toggle}
    />
  );
}

/** It stands at the end of the window, so what comes and goes in it would move the switches above: each
 * line has its place also while the kernel does not run. */
function State() {
  const note = () => (isMissing() ? t("sidebar.needsKernel") : statusNote());
  return (
    <View class="mt-auto gap-1">
      <Card class="gap-3 px-2.5 py-3">
        <If when={windowSize().height >= PICTURE_HEIGHT && !isWelcoming()}>
          <View class="-mx-2.5 -mt-3">
            <Scene size="band" sailing={statusTone() === "success"} />
          </View>
        </If>
        <View class="gap-1">
          <View class="flex-row items-center gap-2">
            <Label kind="title" tone={statusTone()} class="flex-1">
              {statusText()}
            </Label>
            <Power />
          </View>
          <View class={isMissing() ? "" : "min-h-15 gap-1"}>
            <If when={note()}>{(text) => <Label kind="note">{text()}</Label>}</If>
            <If when={isRunning()}>
              <CurrentNode />
            </If>
            <If when={!isMissing()}>
              <Tile
                testID="side-speed"
                accessibilityLabel={t("sidebar.speeds", {
                  down: rate(snapshot().downloadRate),
                  up: rate(snapshot().uploadRate),
                })}
                class="mt-auto flex-row gap-1"
                onPress={() => openPage("connections")}
              >
                <Speed icon="arrowDown" of={snapshot().downloadRate} label={t("sidebar.down")} />
                <Speed icon="arrowUp" of={snapshot().uploadRate} label={t("sidebar.up")} />
              </Tile>
            </If>
          </View>
        </View>
        <If when={!isMissing()}>
          <View class="gap-3 border-t border-border pt-3">
            <Taker
              id="side-system-proxy"
              label={t("sidebar.systemProxy")}
              on={settings().systemProxy}
              onChange={setSystemProxy}
            />
            <Taker id="side-tun" label={t("sidebar.tun")} on={settings().tun} onChange={setTun} />
            <View class="flex-row items-center gap-2">
              <Label class="flex-1">{t("sidebar.mode")}</Label>
              {/* As wide as the longest needs, whatever it says. */}
              <View class={language() === "zh" ? "w-25" : "w-23"}>
                <Select
                  testID="mode"
                  fill
                  accessibilityLabel={t("sidebar.mode")}
                  of={MODES.map((m) => ({ value: m.mode, label: m.label }))}
                  // Only a kernel that runs knows its mode.
                  value={isRunning() ? mode() : ""}
                  other={isRunning() ? modeLabel() : "–"}
                  disabled={!isRunning()}
                  onChange={({ value }) => void setMode(value)}
                />
              </View>
              <IconButton
                testID="check-network"
                icon="activity"
                label={t("sidebar.check")}
                disabled={!isRunning()}
                onPress={checkNetwork}
              />
            </View>
          </View>
        </If>
      </Card>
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
    <View class="mx-px px-2.5">
      <If when={!isMissing()}>
        <Program name={t("sidebar.kernel")} memory={memory()?.kernel} withShared={memory()?.kernelWithShared}>
          <IconButton
            quiet
            testID="restart-kernel"
            icon="restart"
            label={t("sidebar.restartKernel")}
            busy={restarting()}
            disabled={!isRunning()}
            onPress={() => void restart()}
          />
        </Program>
      </If>
      <Program name={t("sidebar.app")} memory={memory()?.app}>
        <IconButton
          quiet
          testID="restart-app"
          icon="restart"
          label={t("sidebar.restartApp")}
          onPress={() => void restartApp()}
        />
      </Program>
    </View>
  );
}

/** With `withShared` the memory is that at most, as the system does not tell what is the program's alone. */
function Program(props: { name: string; memory?: number | null; withShared?: boolean; children?: JSX.Element }) {
  const used = () =>
    props.memory ? t("sidebar.memory", { size: `${props.withShared ? "≤ " : ""}${bytes(props.memory)}` }) : "–";
  const about = () => (props.withShared ? t("sidebar.sharedMemory") : t("sidebar.ownMemory"));
  return (
    <View class="flex-row items-center gap-1">
      <Label kind="note" class="flex-1">
        {props.name}
      </Label>
      <Clipped kind="note" class="tabular-nums" text={used()} detail={props.memory ? about() : ""} />
      <View class="-me-2">{props.children}</View>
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

/** The node most of the traffic goes through, and where that comes out, or whose it is before that was
 * looked for. */
function CurrentNode() {
  const node = () => currentNode();
  const origin = (name: string) => exitPlace(name) || linesOf(name).source;
  return (
    <If when={node()}>
      {(found) => (
        <Tile
          testID="side-node"
          accessibilityLabel={t("sidebar.switchNode", { node: nodeDetail(found()) })}
          class="gap-1"
          onPress={openChoice}
        >
          <View class="flex-row items-center gap-2">
            <Clipped class="flex-1" text={linesOf(found().name).title} detail={found().name} />
            <If when={found().delay != null}>
              <Label kind="note" tone={found().delay === 0 ? "danger" : undefined} class="tabular-nums">
                {delayText(found().delay ?? 0)}
              </Label>
            </If>
          </View>
          <If when={statusNote() ? "" : origin(found().name)}>
            {(place) => <Clipped kind="note" text={place()} detail={exitDetail(found().name) || place()} />}
          </If>
        </Tile>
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
