// What the views of the rules page share.
import { mode, modeLabel, setMode, status } from "./kernel";
import { openSettings, rulesView, setRulesView, type RulesView } from "./navigation";
import { attentionOn } from "./reminders";
import { settings } from "./settings";
import { Button } from "./ui/button";
import { Tabs } from "./ui/choice";
import { Notice } from "./ui/notice";

const VIEWS: { value: RulesView; label: string; testID: string }[] = [
  { value: "rules", label: "规则", testID: "show-rules" },
  { value: "groups", label: "分组", testID: "show-groups" },
  { value: "programs", label: "软件", testID: "show-programs" },
  { value: "sets", label: "规则集", testID: "show-rule-sets" },
];

export function ViewTabs() {
  return (
    <Tabs
      accessibilityLabel="规则页内容"
      of={VIEWS.map((v) => ({ ...v, attention: v.value === "sets" ? attentionOn("rules") : "" }))}
      value={rulesView()}
      onChange={({ value }) => setRulesView(value)}
    />
  );
}

/** Whether the kernel's mode leaves the rules out. */
export const areRulesOff = () => status().kind === "running" && mode() !== "rule";

/** Says so, as a change of the rules would seem to do nothing. */
export function ModeNotice() {
  return (
    <If when={areRulesOff()}>
      <Notice text={`现在是「${modeLabel()}」，规则暂时不生效。`}>
        <Button testID="back-to-rules" label="改回按规则" onPress={() => void setMode("rule")} />
      </Notice>
    </If>
  );
}

/** Whether the kernel cannot tell which program a connection is from. */
export const isBlind = () => !settings().authorized;

/** Says so where a rule about a program would seem to work. */
export function RightsNotice() {
  return (
    <If when={isBlind()}>
      <Notice text="内核没有 root 权限，看不到连接属于哪个软件，按软件的规则不会生效。">
        <Button testID="see-rights" label="内核权限…" onPress={() => openSettings("kernel")} />
      </Notice>
    </If>
  );
}
