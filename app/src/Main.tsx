import { Text, View } from "nsh";
import { Tab, Tabs } from "nsh/base";
import { Menu } from "nsh/desktop";
import { Connections } from "./Connections";
import { Action, MenuButton } from "./controls";
import { failure, failureProblem, leave, leaving } from "./health";
import { modeLabel, page, status, statusText, toggle, type Page } from "./kernel";
import { Logs } from "./Logs";
import { modeMenu } from "./menus";
import { Nodes } from "./Nodes";
import { RulesPage } from "./RulesPage";
import { SettingsPage } from "./SettingsPage";
import { SubscriptionsPage } from "./SubscriptionsPage";

const ACTIONS = { stopped: "启动", starting: "启动中…", running: "停止", failed: "启动" };

export function Main() {
  return (
    <View class="flex-1 bg-background">
      <View class="flex-row items-center gap-4 px-4 py-3">
        <Tabs class="flex-row gap-1 rounded-lg bg-muted p-1" indicatorClass="inset-y-1 rounded-md bg-background">
          <PageTab value="nodes" label="节点" />
          <PageTab value="connections" label="连接" />
          <PageTab value="rules" label="规则" />
          <PageTab value="subscriptions" label="订阅" />
          <PageTab value="logs" label="日志" />
          <PageTab value="settings" label="设置" />
        </Tabs>
        <Text class="flex-1 text-right text-sm text-muted-foreground">{statusText()}</Text>
        <If when={status().kind === "running"}>
          <MenuButton testID="mode" label={modeLabel()} onPress={() => void Menu.popup(modeMenu())} />
        </If>
        <Action
          testID="toggle"
          kind="primary"
          label={ACTIONS[status().kind]}
          disabled={status().kind === "starting"}
          onPress={toggle}
        />
      </View>
      <If when={failure() !== null}>
        <FailureBar />
      </If>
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
    </View>
  );
}

/** Says which node does not answer, and offers the automatic group. */
function FailureBar() {
  return (
    <View class="mx-4 mb-3 flex-row items-center gap-3 rounded-lg border border-border bg-destructive/10 px-3 py-2">
      <Text class="flex-1 text-sm text-destructive">
        {`节点 ${failure()?.node} 没有响应${failureProblem() ? `。切换失败：${failureProblem()}` : ""}`}
      </Text>
      <If when={!!failure()?.substitute}>
        <Action
          testID="leave-node"
          kind="primary"
          label={leaving() ? "切换中…" : `切换到 ${failure()?.substitute}`}
          disabled={leaving()}
          onPress={leave}
        />
      </If>
    </View>
  );
}

function PageTab(props: { value: Page; label: string }) {
  return (
    <Tab
      testID={`page-${props.value}`}
      selected={page() === props.value}
      onPress={() => page.set(props.value)}
      class="group rounded-md px-4 py-1.5"
    >
      <Text class="text-sm text-muted-foreground group-selected:text-foreground">{props.label}</Text>
    </Tab>
  );
}
