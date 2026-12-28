// What stays in sight on every page: the way to the pages, and at the end whether the traffic goes through
// a node and which one.
import { View } from "nsh";
import type { Member } from "app-native";
import { exitDetail, exitPlace } from "./exits";
import { delayText } from "./format";
import { currentNode, linesOf } from "./groups";
import { t } from "./i18n";
import { isRunning, rateNow, restarting, snapshot, status, toggle } from "./kernel";
import { openPage, page, PAGES } from "./navigation";
import { attentionOn } from "./reminders";
import { flipSidebar, hasRoom, isCompact } from "./side";
import { statusNote, statusText, statusTone } from "./status";
import { openChoice } from "./Nodes";
import { IconButton, Tile } from "./ui/button";
import { WayIcon } from "./ui/chart";
import { NavTabs, Switch } from "./ui/choice";
import { Clipped } from "./ui/clipped";
import { Label } from "./ui/label";
import { Card } from "./ui/surface";
import { SideBar } from "./ui/title-bar";
import { isMissing } from "./updates";

export function Sidebar() {
  return (
    <SideBar compact={isCompact()} fold={hasRoom() ? <Fold /> : undefined}>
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

const Fold = () => (
  <IconButton
    quiet
    testID="fold-sidebar"
    icon="panelLeft"
    label={isCompact() ? t("sidebar.unfold") : t("sidebar.fold")}
    onPress={flipSidebar}
  />
);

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

/** It stands at the end of the window, so what comes and goes in it would move the switch above: each line
 * has its place also while the kernel does not run. */
function State() {
  const note = () => (isMissing() ? t("sidebar.needsKernel") : statusNote());
  return (
    <Card class="mt-auto gap-2 px-3 py-2.5">
      <View class="flex-row items-center gap-2">
        <Label kind="title" tone={statusTone()} class="min-w-0 flex-1 truncate">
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
              down: rateNow(snapshot().downloadRate),
              up: rateNow(snapshot().uploadRate),
            })}
            class="mt-auto flex-row gap-1"
            onPress={() => openPage("connections")}
          >
            <Speed way="down" of={snapshot().downloadRate} label={t("sidebar.down")} />
            <Speed way="up" of={snapshot().uploadRate} label={t("sidebar.up")} />
          </Tile>
        </If>
      </View>
    </Card>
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
          <View class="flex-row items-baseline gap-2">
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

function Speed(props: { way: "down" | "up"; of: number; label: string }) {
  return (
    <View class="flex-1 flex-row items-center gap-1" accessibilityLabel={`${props.label} ${rateNow(props.of)}`}>
      <WayIcon of={props.way} size="sm" />
      <Label kind="note" class="tabular-nums">
        {rateNow(props.of)}
      </Label>
    </View>
  );
}
