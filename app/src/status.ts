// Whether the traffic goes through a node, in words and in a tone: what the sidebar and the tray tell.
import { currentNode, linesOf } from "./groups";
import { isRunning, mainWay, mode, modeLabel, proxyProblem, proxyTaken, restarting, status } from "./kernel";
import { NOWHERE } from "./names";
import { settings } from "./settings";
import type { LabelLook } from "./ui/label";

/** Whether programs come by without being told to. Without it only those that name the port do. */
export const takesTraffic = () => settings().tun || (settings().systemProxy && !proxyProblem() && !proxyTaken());
/** Whether only what the rules name goes through nodes, which is a way to use them. */
export const isByRulesOnly = () => mode() === "rule" && mainWay() === "DIRECT";
/** Whether what comes by goes straight on, though the mode is one with nodes. */
const usesNoNode = () => mode() !== "direct" && !isByRulesOnly() && currentNode()?.name === "DIRECT";
const isRefused = () => currentNode()?.name === NOWHERE;

export function statusText(): string {
  if (restarting() && ["stopped", "starting"].includes(status().kind)) return "正在重启";
  switch (status().kind) {
    case "stopped":
      return "未运行";
    case "starting":
      return "正在启动";
    case "running":
      // A mode that leaves the rules out is easy to forget.
      return mode() === "rule" ? "运行中" : `运行中 · ${modeLabel()}`;
    case "failed":
      return "内核出错";
  }
}

/** Green is for traffic that takes the way the user means it to, and not for a kernel that runs. */
export function statusTone(): LabelLook["tone"] {
  if (status().kind === "failed") return "danger";
  if (!isRunning() || !takesTraffic() || mode() === "direct") return "muted";
  return usesNoNode() || isRefused() ? "warning" : "success";
}

/** What a look at the status alone would get wrong; empty when there is nothing. */
export function statusNote(): string {
  switch (status().kind) {
    case "starting":
      return "启动完成前，软件直接上网";
    case "running":
      if (!takesTraffic()) return "没有接管流量，仅代理端口可用";
      if (isRefused()) return "策略组没有节点，连接会被拒绝";
      if (isByRulesOnly()) return "只有规则指定的流量走节点";
      return usesNoNode() ? "没有使用节点，流量直接出去" : "";
    default:
      return "软件直接上网，不经过节点";
  }
}

/** The same in one line, for the menu of the tray. */
export function trayLine(): string {
  if (!isRunning()) return `${statusText()}，软件直接上网`;
  const node = currentNode();
  return [statusText(), takesTraffic() ? (node ? linesOf(node.name).title : "") : "没有接管流量"]
    .filter((p) => p !== "")
    .join(" · ");
}
