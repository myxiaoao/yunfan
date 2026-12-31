// The local ports with a way of their own, beside the one all programs share.
import { Ports, type Port, type PortRule } from "app-native";
import { newDraft } from "./drafts";
import { t } from "./i18n";
import { loadRuleSets } from "./rule-sets";
import { change, changing } from "./settings";
import { state } from "./state";
import { glide } from "./ui/motion";

/** A port while it is put in. */
export interface PortDraft {
  /** The number it had, or `null` for a new one. */
  old: number | null;
  port: string;
  target: string;
  note: string;
  /** Its own rules, first match first. */
  rules: PortRule[];
  user: string;
  /** What is typed of it; empty keeps the one there is. */
  password: string;
  /** The most it downloads and uploads, in megabits a second; empty for no limit. */
  down: string;
  up: string;
  /** The one address it leads to; empty for a proxy. */
  to: string;
}

export const NO_DRAFT: PortDraft = {
  old: null,
  port: "",
  target: "",
  note: "",
  rules: [],
  user: "",
  password: "",
  down: "",
  up: "",
  to: "",
};

/** A number few programs take, for the first; the next ones count on. */
const FIRST_PORT = 7901;

const [ports, setPorts] = state<Port[]>([]);
/** What one can lead to. */
const [portTargets, setPortTargets] = state<string[]>([]);
const form = newDraft<PortDraft>((d) => (d.old ? t("ports.port", { port: d.old }) : t("ports.newPort")), glide);
export const { now: portDraft, change: changePort, leave: leavePort, close: closePort } = form;
export { ports, portTargets };

const changeRules = (f: (rules: PortRule[]) => PortRule[]) => changePort({ rules: f(portDraft()?.rules ?? []) });
export const addPortRule = () =>
  changeRules((rules) => [...rules, { kind: "domain_suffix", value: "", target: "DIRECT" }]);
export const changePortRule = (at: number, part: Partial<PortRule>) =>
  changeRules((rules) => rules.map((r, i) => (i === at ? { ...r, ...part } : r)));
export const removePortRule = (at: number) => changeRules((rules) => rules.filter((_, i) => i !== at));

/** Reads them anew: groups and subscriptions change their names on other pages. */
export async function loadPorts() {
  void loadRuleSets();
  const [list, targets] = await Promise.all([Ports.list(), Ports.targets()]);
  setPorts(list);
  setPortTargets(targets);
}

export function newPort() {
  const port = String(Math.max(FIRST_PORT - 1, ...ports().map((p) => p.port)) + 1);
  return form.open({ ...NO_DRAFT, port });
}

const limitText = (limit: number) => (limit ? String(limit) : "");
export const editPort = (of: Port) => {
  const [down, up] = [limitText(of.down), limitText(of.up)];
  return form.open({ ...of, old: of.port, port: String(of.port), password: "", down, up });
};
export async function savePort() {
  if (changing()) return;
  await form.save(send, (sent) => ({ old: Number(sent.port) }));
}

function send(now: PortDraft) {
  const { old, port, target, note, password, to } = now;
  // What only a proxy has is out of sight for a port that is none. And a row that was never filled in is no rule.
  const user = to.trim() ? "" : now.user;
  const rules = to.trim() ? [] : now.rules.filter((r) => r.value.trim() !== "");
  const limits = { down: Number(now.down), up: Number(now.up) };
  const next = { port: Number(port), target, note, rules, user, to, ...limits, taken: false };
  return act(() => Ports.save(old, next, password));
}

export async function removePort(port: number) {
  // What was typed for it goes along.
  if ((await act(() => Ports.remove(port))) && portDraft()?.old === port) closePort();
}

const act = (action: () => Promise<unknown>) =>
  change("ports", async () => {
    await action();
    await loadPorts();
  });
