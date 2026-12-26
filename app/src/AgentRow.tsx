// Whether the command line and AI tools may ask the app, and how to set them up.
import { Clipboard, signal } from "nsh";
import { done, installCommand, installNote, MCP_COMMAND } from "./agent";
import { dateTime } from "./format";
import { t } from "./i18n";
import { ProblemOf, Switch } from "./SettingRow";
import { changing, setAgent, setAgentUsage, settings, type AgentAccess } from "./settings";
import { Button } from "./ui/button";
import { Label } from "./ui/label";
import { Select } from "./ui/select";
import { Item, Row } from "./ui/surface";

const ACCESS: { value: AgentAccess; label: string }[] = [
  {
    value: "off",
    get label() {
      return t("agentRow.off");
    },
  },
  {
    value: "read",
    get label() {
      return t("agentRow.read");
    },
  },
  {
    value: "control",
    get label() {
      return t("agentRow.control");
    },
  },
];
const ABOUT: Record<AgentAccess, string> = {
  get off() {
    return t("agentRow.offDetail");
  },
  get read() {
    return t("agentRow.readDetail");
  },
  get control() {
    return t("agentRow.controlDetail");
  },
};

export function AgentRow() {
  const copied = signal(false);
  const copy = async () => {
    await Clipboard.writeText(MCP_COMMAND);
    copied.set(true);
    setTimeout(() => copied.set(false), 1500);
  };
  const access = () => settings().agent as AgentAccess;
  return (
    <>
      <Item>
        <Row title={t("agentRow.title")} detail={ABOUT[access()]}>
          <Select
            testID="agent"
            accessibilityLabel={t("agentRow.title")}
            disabled={changing()}
            of={ACCESS}
            value={access()}
            onChange={({ value }) => void setAgent(value)}
          />
        </Row>
        <ProblemOf subject="agent" />
        <If when={done().length}>
          <Label kind="note">{t("agentRow.done")}</Label>
          <Each of={done()} key="index">
            {(one) => <Label kind="note">{`${dateTime(one().at)} ${one().what}`}</Label>}
          </Each>
        </If>
      </Item>
      <If when={access() !== "off"}>
        <Item>
          <Row title={t("agentRow.usage")} detail={t("agentRow.usageDetail")}>
            <Switch id="agent-usage" label={t("agentRow.usage")} on={settings().agentUsage} onChange={setAgentUsage} />
          </Row>
        </Item>
        <Item>
          <Row title={t("agentRow.connect")} detail={t("agentRow.connectDetail")}>
            <Button testID="install-command" label={t("agentRow.install")} onPress={installCommand} />
            <Button testID="copy-mcp" label={copied() ? t("common.copied") : t("agentRow.copy")} onPress={copy} />
          </Row>
          <If when={installNote()}>
            {(note) => (
              <Label kind="detail" tone={note().isProblem ? "danger" : undefined} class="select-text">
                {note().text}
              </Label>
            )}
          </If>
        </Item>
      </If>
    </>
  );
}
