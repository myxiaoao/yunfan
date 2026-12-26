// Whether the traffic goes through a node, in words and in a tone: what the sidebar and the tray tell.
import { currentNode, linesOf } from "./groups";
import { t } from "./i18n";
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
  if (restarting() && ["stopped", "starting"].includes(status().kind)) return t("status.restarting");
  switch (status().kind) {
    case "stopped":
      return t("status.stopped");
    case "starting":
      return t("status.starting");
    case "running":
      // A mode that leaves the rules out is easy to forget.
      return mode() === "rule" ? t("status.running") : t("status.runningIn", { mode: modeLabel() });
    case "failed":
      return t("status.failed");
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
      return t("status.direct");
    case "running":
      if (!takesTraffic()) return t("status.portOnly");
      if (isRefused()) return t("status.refused");
      if (isByRulesOnly()) return t("status.byRules");
      return usesNoNode() ? t("status.noNode") : "";
    default:
      return t("status.allDirect");
  }
}

/** The same in one line, for the menu of the tray. */
export function trayLine(): string {
  if (!isRunning()) return t("status.trayDirect", { status: statusText() });
  const node = currentNode();
  return [statusText(), takesTraffic() ? (node ? linesOf(node.name).title : "") : t("status.notCaptured")]
    .filter((p) => p !== "")
    .join(" · ");
}
