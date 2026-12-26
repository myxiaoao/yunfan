// Whether the sites people use open, each the way the rules send it.
import { Storage } from "nsh";
import { Kernel, type Visit } from "app-native";
import { message } from "./kernel";
import { state } from "./state";

const OWN = "sites.own";
/** As many at a time: more would wait for each other at the node. */
const WORKERS = 4;

export type Kind = "china" | "abroad" | "ai" | "work" | "own";
const COMMON: { kind: Kind; hosts: string[] }[] = [
  { kind: "china", hosts: ["www.baidu.com", "www.qq.com", "www.bilibili.com"] },
  { kind: "abroad", hosts: ["www.google.com", "www.youtube.com", "www.wikipedia.org"] },
  { kind: "ai", hosts: ["chatgpt.com", "claude.ai", "gemini.google.com"] },
  { kind: "work", hosts: ["github.com", "registry.npmjs.org", "registry-1.docker.io"] },
];

export type Result = Visit | { failed: string };

const [own, setOwn] = state<string[]>([]);
const [results, setResults] = state<Map<string, Result>>(new Map());
const [visiting, setVisiting] = state<string[]>([]);
export { own, results, visiting };

export const sites = () => (own().length ? [...COMMON, { kind: "own" as const, hosts: own() }] : COMMON);

export async function loadSites() {
  const stored = await Storage.getItem(OWN).catch(() => null);
  if (stored) setOwn(JSON.parse(stored) as string[]);
}

const keep = (next: string[]) => {
  setOwn(next);
  Storage.setItem(OWN, JSON.stringify(next)).catch(() => {});
};

/** The host of what was typed, when there is one. */
const hostOf = (text: string) => /^(?:\w+:\/\/)?([^\s/:?#]+\.[^\s/:?#]+)/.exec(text.trim())?.[1]?.toLowerCase();

/** Adds a site and visits it; whether it is one. */
export function addSite(text: string): boolean {
  const host = hostOf(text);
  if (!host) return false;
  if (!sites().some((s) => s.hosts.includes(host))) keep([...own(), host]);
  void visitAll([host]);
  return true;
}

export const removeSite = (host: string) => keep(own().filter((h) => h !== host));

/** Visits these, or all, and shows what comes of each as it comes. */
export async function visitAll(hosts = sites().flatMap((s) => s.hosts)) {
  const left = hosts.filter((h) => !visiting().includes(h));
  setVisiting([...visiting(), ...left]);
  const work = async () => {
    for (let host = left.shift(); host; host = left.shift()) {
      const at = host;
      const result = await Kernel.visit(at).catch((e): Result => ({ failed: message(e) }));
      setResults(new Map(results()).set(at, result));
      setVisiting(visiting().filter((h) => h !== at));
    }
  };
  await Promise.all(Array.from({ length: WORKERS }, work));
}

export const didOpen = (result: Result | undefined) => !!result && !("failed" in result) && result.delay != null;

/** What those that do not open have in common: the end of their way, when there are several and it is one. */
export function culprit(): string | null {
  const bad = [...results().values()].filter((r) => !didOpen(r));
  const ends = new Set(bad.map((r) => ("failed" in r ? "" : (r.way.at(-1) ?? ""))));
  const [end] = ends;
  const isFine = [...results().values()].some((r) => didOpen(r) && !("failed" in r) && r.way.at(-1) === end);
  return bad.length > 1 && ends.size === 1 && end && !isFine ? end : null;
}
