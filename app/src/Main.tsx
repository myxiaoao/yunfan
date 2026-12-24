import { View, windowSize } from "nsh";
import { Connections } from "./Connections";
import { away, failure, failureProblem, leave, leaving, returnTo, type Away, type Failure } from "./health";
import { rate } from "./format";
import {
  advice,
  dismissFailed,
  failed,
  mode,
  modeLabel,
  MODES,
  setMode,
  snapshot,
  status,
  statusText,
  toggle,
} from "./kernel";
import { Logs } from "./Logs";
import { openPage, page, PAGES } from "./navigation";
import { Nodes } from "./Nodes";
import { RulesPage } from "./RulesPage";
import { Shortcuts } from "./Shortcuts";
import { SettingsPage } from "./SettingsPage";
import { SubscriptionsPage } from "./SubscriptionsPage";
import { Button } from "./ui/button";
import { PageTabs } from "./ui/choice";
import { Icon, type IconName } from "./ui/icon";
import { Label } from "./ui/label";
import { Notice } from "./ui/notice";
import { Select } from "./ui/select";
import { TitleBar } from "./ui/title-bar";

/** The window's width that holds the speeds beside the pages. */
const ROOM_FOR_SPEED = 960;
/** The width that holds the icons of the pages beside a long state. */
const ROOM_FOR_ICONS = 900;

export function Main() {
  return (
    <View class="flex-1 bg-background">
      <TitleBar>
        <PageTabs
          icons={windowSize().width >= ROOM_FOR_ICONS}
          of={PAGES.map((p) => ({ ...p, testID: `page-${p.value}` }))}
          value={page()}
          onChange={({ value }) => openPage(value)}
        />
        <State />
        <View class="flex-row gap-2">
          <If when={status().kind === "running"}>
            <Select
              testID="mode"
              accessibilityLabel="模式"
              of={MODES.map((m) => ({ value: m.mode, label: m.label }))}
              value={mode()}
              other={modeLabel()}
              onChange={({ value }) => void setMode(value)}
            />
          </If>
          <Button
            testID="toggle"
            variant={status().kind === "running" ? "secondary" : "primary"}
            label={status().kind === "running" ? "停止" : "启动"}
            busy={status().kind === "starting"}
            onPress={toggle}
          />
        </View>
      </TitleBar>
      <If when={reason()}>{(text) => <KernelNotice reason={text()} />}</If>
      <If when={failed()}>
        {(f) => (
          <View class="px-4 pb-3">
            <Notice tone="danger" text={f().what} detail={f().reason}>
              <Button testID="dismiss-failed" label="关闭" onPress={dismissFailed} />
            </Notice>
          </View>
        )}
      </If>
      <If when={failure()}>{(f) => <NodeNotice of={f()} />}</If>
      <Each of={away()} key={(a: Away) => a.node}>
        {(left) => <AwayNotice of={left()} />}
      </Each>
      <If when={page() === "nodes"}>
        <Nodes />
      </If>
      <If when={page() === "connections"}>
        <Connections />
      </If>
      <If when={page() === "rules"}>
        <RulesPage />
      </If>
      <If when={page() === "logs"}>
        <Logs />
      </If>
      <If when={page() === "subscriptions"}>
        <SubscriptionsPage />
      </If>
      <If when={page() === "settings"}>
        <SettingsPage />
      </If>
      <Shortcuts />
    </View>
  );
}

/** Why the kernel does not run, when it should. */
function reason(): string {
  const now = status();
  return now.kind === "failed" ? now.reason : "";
}

/** Whether it runs, and how much goes through it where there is room to say. */
function State() {
  return (
    <View class="flex-1 flex-row items-center justify-end gap-3">
      <If when={status().kind === "running" && windowSize().width >= ROOM_FOR_SPEED}>
        <Speed icon="arrowDown" of={snapshot().downloadRate} label="下载速度" />
        <Speed icon="arrowUp" of={snapshot().uploadRate} label="上传速度" />
      </If>
      <Label kind="detail" class="truncate">
        {statusText()}
      </Label>
    </View>
  );
}

function Speed(props: { icon: IconName; of: number; label: string }) {
  return (
    <View class="w-22 flex-row items-center justify-end gap-1" accessibilityLabel={`${props.label} ${rate(props.of)}`}>
      <Icon name={props.icon} size="sm" />
      <Label kind="note" class="tabular-nums">
        {rate(props.of)}
      </Label>
    </View>
  );
}

function KernelNotice(props: { reason: string }) {
  return (
    <View class="px-4 pb-3">
      <Notice tone="danger" text={`内核没有运行。${advice(props.reason)}`} detail={props.reason}>
        <Button testID="see-log" label="查看日志" onPress={() => openPage("logs")} />
        <Button testID="retry" label="重试" onPress={toggle} />
      </Notice>
    </View>
  );
}

/** Says which node was left without asking. */
function AwayNotice(props: { of: Away }) {
  const automatic = () => [...new Set(props.of.switches.map((s) => s.to))].join("、");
  return (
    <View class="px-4 pb-3">
      <Notice text={`节点 ${props.of.node} 没有响应，已自动改用 ${automatic()}，恢复后会切回来。`}>
        <Button testID="return-to-node" label="现在切回" onPress={() => returnTo(props.of.node)} />
      </Notice>
    </View>
  );
}

/** Says which node does not answer, and offers the automatic group. */
function NodeNotice(props: { of: Failure }) {
  return (
    <View class="px-4 pb-3">
      <Notice
        tone="danger"
        text={`节点 ${props.of.node} 没有响应。`}
        detail={failureProblem() ? `切换失败：${failureProblem()}` : undefined}
      >
        <If when={props.of.substitute}>
          {(substitute) => (
            <Button testID="leave-node" label={`切换到 ${substitute()}`} busy={leaving()} onPress={leave} />
          )}
        </If>
      </Notice>
    </View>
  );
}
