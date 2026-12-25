import { View } from "nsh";
import { Connections } from "./Connections";
import { Logs } from "./Logs";
import { page } from "./navigation";
import { NetworkCheck } from "./NetworkCheck";
import { Nodes } from "./Nodes";
import { ProposalDialog } from "./ProposalDialog";
import { RulesPage } from "./RulesPage";
import { SettingsPage } from "./SettingsPage";
import { Shortcuts } from "./Shortcuts";
import { Sidebar } from "./Sidebar";
import { SubscriptionsPage } from "./SubscriptionsPage";

/** The sidebar lets the window's material through; the page beside it does not, so it reads well over
 * any wallpaper. */
export function Main() {
  return (
    <View class="flex-1 flex-row">
      <Sidebar />
      <View class="min-w-0 flex-1 bg-background">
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
      <NetworkCheck />
      <ProposalDialog />
      <Shortcuts />
    </View>
  );
}
