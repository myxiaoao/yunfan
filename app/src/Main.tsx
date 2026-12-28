import { View } from "nsh";
import { CodeDialog } from "./CodeDialog";
import { Connections } from "./Connections";
import { Logs } from "./Logs";
import { page } from "./navigation";
import { NetworkCheck } from "./NetworkCheck";
import { Nodes } from "./Nodes";
import { Overview } from "./Overview";
import { ImportDialog } from "./ImportDialog";
import { ProposalDialog } from "./ProposalDialog";
import { ReportDialog } from "./ReportDialog";
import { RulesPage } from "./RulesPage";
import { SettingsPage } from "./SettingsPage";
import { Shortcuts } from "./Shortcuts";
import { Sidebar } from "./Sidebar";
import { statusTone } from "./status";
import { SubscriptionsPage } from "./SubscriptionsPage";
import { Stage } from "./ui/layout";

/** The sidebar lets the window's material through; the page beside it does not, so it reads well over
 * any wallpaper. */
export function Main() {
  return (
    <View class="flex-1 flex-row">
      <Sidebar />
      <Stage lit={statusTone() === "success"}>
        <If when={page() === "overview"}>
          <Overview />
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
      </Stage>
      <NetworkCheck />
      <ImportDialog />
      <ProposalDialog />
      <Shortcuts />
      <ReportDialog />
      <CodeDialog />
    </View>
  );
}
