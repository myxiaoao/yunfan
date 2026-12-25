// Whether the command line and AI tools may ask the app, and how to set them up.
import { Clipboard, signal } from "nsh";
import { done, installCommand, installNote, MCP_COMMAND } from "./agent";
import { dateTime } from "./format";
import { ProblemOf, Switch } from "./SettingRow";
import { changing, setAgent, setAgentUsage, settings, type AgentAccess } from "./settings";
import { Button } from "./ui/button";
import { Label } from "./ui/label";
import { Select } from "./ui/select";
import { Item, Row } from "./ui/surface";

const ACCESS: { value: AgentAccess; label: string }[] = [
  { value: "off", label: "关闭" },
  { value: "read", label: "只能查看" },
  { value: "control", label: "可以查看和切换" },
];
const ABOUT: Record<AgentAccess, string> = {
  off: "终端命令和 Claude Code 这类工具不能访问云帆。",
  read: "可以查看节点、规则、日志和正在访问的网站，也可以预览修改，不能执行。",
  control:
    "除了查看，还可以切换节点和模式、添加规则。成批修改或删除规则时，由你在云帆里确认。不能读取订阅链接、停止内核或修改设置。",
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
        <Row title="命令行和 AI 工具" detail={ABOUT[access()]}>
          <Select
            testID="agent"
            accessibilityLabel="命令行和 AI 工具"
            disabled={changing()}
            of={ACCESS}
            value={access()}
            onChange={({ value }) => void setAgent(value)}
          />
        </Row>
        <ProblemOf subject="agent" />
        <If when={done().length}>
          <Label kind="note">打开云帆以来的修改：</Label>
          <Each of={done()} key="index">
            {(one) => <Label kind="note">{`${dateTime(one().at)} ${one().what}`}</Label>}
          </Each>
        </If>
      </Item>
      <If when={access() !== "off"}>
        <Item>
          <Row
            title="允许查看访问汇总"
            detail="让 AI 工具读取最近 7 天哪些软件访问过哪些网站、各多少次，用来分析规则。这些内容会发给它的服务商。"
          >
            <Switch id="agent-usage" label="允许查看访问汇总" on={settings().agentUsage} onChange={setAgentUsage} />
          </Row>
        </Item>
        <Item>
          <Row title="接入方法" detail="先安装 yunfan 命令；要给 Claude Code 使用，再复制接入命令到终端运行。">
            <Button testID="install-command" label="安装命令" onPress={installCommand} />
            <Button testID="copy-mcp" label={copied() ? "已复制" : "复制接入命令"} onPress={copy} />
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
