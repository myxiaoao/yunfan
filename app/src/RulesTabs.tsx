// What the views of the rules page share.
import { hasLocked } from "./groups";
import { t } from "./i18n";
import { mode, modeLabel, setMode, status } from "./kernel";
import { openSettings, rulesView, setRulesView, type RulesView } from "./navigation";
import { attentionOn } from "./reminders";
import { settings } from "./settings";
import { Button } from "./ui/button";
import { Tabs } from "./ui/choice";
import { Notice } from "./ui/notice";

const VIEWS: { value: RulesView; label: string; testID: string }[] = [
  {
    value: "rules",
    get label() {
      return t("rulesTabs.rules");
    },
    testID: "show-rules",
  },
  {
    value: "groups",
    get label() {
      return t("rulesTabs.groups");
    },
    testID: "show-groups",
  },
  {
    value: "programs",
    get label() {
      return t("rulesTabs.programs");
    },
    testID: "show-programs",
  },
  {
    value: "sets",
    get label() {
      return t("rulesTabs.sets");
    },
    testID: "show-rule-sets",
  },
];

export function ViewTabs() {
  return (
    <Tabs
      accessibilityLabel={t("rulesTabs.views")}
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
      <Notice text={t(hasLocked() ? "rulesTabs.onlyLocked" : "rulesTabs.unused", { mode: modeLabel() })}>
        <Button testID="back-to-rules" label={t("rulesTabs.backToRules")} onPress={() => void setMode("rule")} />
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
      <Notice text={t("rulesTabs.noPermission")}>
        <Button testID="see-rights" label={t("rulesTabs.permission")} onPress={() => openSettings("kernel")} />
      </Notice>
    </If>
  );
}
