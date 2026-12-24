import { Text, View } from "nsh";
import { Connections } from "./Connections";
import { failure, failureProblem, leave, leaving, type Failure } from "./health";
import { modeLabel, status, statusText, toggle } from "./kernel";
import { Logs } from "./Logs";
import { modeMenu } from "./menus";
import { openPage, page, PAGES } from "./navigation";
import { Nodes } from "./Nodes";
import { RulesPage } from "./RulesPage";
import { SettingsPage } from "./SettingsPage";
import { SubscriptionsPage } from "./SubscriptionsPage";
import { Button } from "./ui/button";
import { Tabs } from "./ui/choice";
import { Dropdown } from "./ui/menu";
import { TitleBar } from "./ui/title-bar";

const ACTIONS = { stopped: "启动", starting: "启动中…", running: "停止", failed: "启动" };

export function Main() {
  return (
    <View class="flex-1 bg-background">
      <TitleBar>
        <Tabs
          accessibilityLabel="页面"
          size="lg"
          of={PAGES.map((p) => ({ ...p, testID: `page-${p.value}` }))}
          value={page()}
          onChange={({ value }) => openPage(value)}
        />
        <Text class="flex-1 truncate text-right text-sm text-muted-foreground">{statusText()}</Text>
        <If when={status().kind === "running"}>
          <Dropdown testID="mode" label={modeLabel()} accessibilityLabel={`模式：${modeLabel()}`} items={modeMenu()} />
        </If>
        <Button
          testID="toggle"
          variant="primary"
          label={ACTIONS[status().kind]}
          busy={status().kind === "starting"}
          onPress={toggle}
        />
      </TitleBar>
      <If when={failure()}>{(f) => <FailureBar of={f()} />}</If>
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
function FailureBar(props: { of: Failure }) {
  return (
    <View class="mx-4 mb-3 flex-row items-center gap-3 rounded-lg border border-border bg-destructive/10 px-3 py-2">
      <Text class="flex-1 text-sm text-destructive">
        {`节点 ${props.of.node} 没有响应${failureProblem() ? `。切换失败：${failureProblem()}` : ""}`}
      </Text>
      <If when={props.of.substitute}>
        {(substitute) => (
          <Button
            testID="leave-node"
            variant="primary"
            label={leaving() ? "切换中…" : `切换到 ${substitute()}`}
            busy={leaving()}
            onPress={leave}
          />
        )}
      </If>
    </View>
  );
}
