// Where the nodes come out, and which services take visitors from there.
import { Exits, type Exit } from "app-native";
import { countryName } from "./countries";
import { dateTime } from "./format";
import { message } from "./kernel";
import { state } from "./state";

const REFRESH_MS = 1000;

/** By the name of the node. */
const [exits, setExits] = state<Map<string, Exit>>(new Map());
const [checkingExits, setCheckingExits] = state(false);
const [exitsProblem, setExitsProblem] = state("");
export { checkingExits, exitsProblem };

export async function loadExits() {
  setExits(new Map((await Exits.list()).map((e) => [e.node, e])));
}

/** Checks all nodes, and shows what is found as it comes. */
export async function checkExits() {
  if (checkingExits()) return;
  setCheckingExits(true);
  setExitsProblem("");
  const timer = setInterval(() => void loadExits().catch(() => {}), REFRESH_MS);
  try {
    await Exits.check();
  } catch (e) {
    setExitsProblem(message(e));
  } finally {
    clearInterval(timer);
    await loadExits().catch(() => {});
    setCheckingExits(false);
  }
}

/** `香港 · 不支持 ChatGPT`: the place, and what is missing there. Empty before a check. */
export function exitLine(node: string): string {
  const exit = exits().get(node);
  if (!exit?.ip) return "";
  const missing = exit.refused.length ? `不支持 ${exit.refused.join("、")}` : "";
  return [countryName(exit.country), missing || (exit.works.length ? "服务都支持" : "")]
    .filter((p) => p !== "")
    .join(" · ");
}

/** What a search can find a node by: its place, and what takes visitors from there. */
export function exitWords(node: string): string {
  const exit = exits().get(node);
  return exit?.ip ? `${countryName(exit.country)} ${exit.works.join(" ")}` : "";
}

/** All that was found, a thing to a line. */
export function exitDetail(node: string): string {
  const exit = exits().get(node);
  if (!exit?.ip) return "";
  const lines = [
    `出口 ${exit.ip}，${countryName(exit.country)}`,
    exit.works.length ? `支持这个地区：${exit.works.join("、")}` : "",
    exit.refused.length ? `不支持这个地区：${exit.refused.join("、")}` : "",
    exit.unknown.length ? `没有明确结果：${exit.unknown.join("、")}` : "",
    `检测于 ${dateTime(exit.at)}`,
  ];
  return lines.filter((l) => l !== "").join("\n");
}
