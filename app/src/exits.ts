// Where the nodes come out, and which services take visitors from there.
import { Exits, type Exit } from "app-native";
import { cityName, countryName, flagOf } from "./countries";
import { dateTime } from "./format";
import { listed, t } from "./i18n";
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

/** The city, unless it says no more than the country does. */
const cityOf = (exit: Exit) => (["HK", "MO", "SG"].includes(exit.country) ? "" : cityName(exit.country, exit.city));
function placeOf(exit: Exit): string {
  const [country, city] = [countryName(exit.country), cityOf(exit)];
  return country && city ? t("exits.place", { country, city }) : country || city;
}
/** The same after the flag, unless the node has that in its name. */
function flaggedPlace(exit: Exit): string {
  const flag = flagOf(exit.country);
  return flag && !exit.node.includes(flag) ? `${flag} ${placeOf(exit)}` : placeOf(exit);
}

/** Where a node comes out: `🇯🇵 日本 东京`, or empty before a check. */
export function exitPlace(node: string): string {
  const exit = exits().get(node);
  return exit?.country ? flaggedPlace(exit) : "";
}
/** The address it comes out from, or empty before a check. */
export const exitIp = (node: string) => exits().get(node)?.ip ?? "";
/** Whether a check asked it, also without an answer. */
export const isChecked = (node: string) => exits().has(node);
export const exitCountry = (node: string) => exits().get(node)?.country ?? "";

/** The countries nodes come out in, as two letters each: that of the most nodes first. */
export function exitCountries(): { country: string; count: number }[] {
  const counts = new Map<string, number>();
  for (const { country } of exits().values()) if (country) counts.set(country, (counts.get(country) ?? 0) + 1);
  return [...counts].sort((a, b) => b[1] - a[1]).map(([country, count]) => ({ country, count }));
}

/** The services the nodes were tried with. */
export const exitServices = () => [
  ...new Set([...exits().values()].flatMap((e) => [...e.works, ...e.refused, ...e.unknown])),
];

/** The place, and what is missing there, or what is sure to work when not all gave an answer. */
function lineOf(place: string, exit: Exit): string {
  const works = exit.unknown.length ? t("exits.works", { names: listed(exit.works) }) : t("exits.allWork");
  const missing = exit.refused.length ? t("exits.missing", { names: listed(exit.refused) }) : "";
  return [place, missing || (exit.works.length ? works : "")].filter((p) => p !== "").join(" · ");
}

/** `🇭🇰 香港 · 不支持 ChatGPT`, or empty before a check. */
export function exitLine(node: string): string {
  const exit = exits().get(node);
  return exit?.ip ? lineOf(flaggedPlace(exit), exit) : "";
}

/** The same for nodes it is the same for, whatever their names have; empty when they differ. */
export function sharedExit(nodes: string[]): string {
  const found = nodes.map((n) => exits().get(n));
  const lines = new Set(found.map((exit) => (exit?.ip ? lineOf(placeOf(exit), exit) : "")));
  const [line] = lines;
  return line && lines.size === 1 ? `${flagOf(found[0]!.country)} ${line}`.trim() : "";
}

/** What a service said to a visitor from a node: `works` is `null` where the answer was not clear. */
export interface Service {
  name: string;
  works: boolean | null;
}

export function servicesOf(node: string): Service[] {
  const exit = exits().get(node);
  if (!exit) return [];
  const all = (names: string[], works: boolean | null) => names.map((name) => ({ name, works }));
  return [...all(exit.works, true), ...all(exit.refused, false), ...all(exit.unknown, null)];
}

/** What a search can find a node by: its place, and what takes visitors from there. */
export function exitWords(node: string): string {
  const exit = exits().get(node);
  return exit?.ip ? `${placeOf(exit)} ${exit.city} ${exit.works.join(" ")}` : "";
}

/** All that was found, a thing to a line. */
export function exitDetail(node: string): string {
  const exit = exits().get(node);
  if (!exit?.ip) return "";
  const lines = [
    t("exits.exit", { ip: exit.ip, place: placeOf(exit) }),
    exit.works.length ? t("exits.worksHere", { names: listed(exit.works) }) : "",
    exit.refused.length ? t("exits.missingHere", { names: listed(exit.refused) }) : "",
    exit.unknown.length ? t("exits.unclear", { names: listed(exit.unknown) }) : "",
    t("exits.checked", { time: dateTime(exit.at) }),
  ];
  return lines.filter((l) => l !== "").join("\n");
}
