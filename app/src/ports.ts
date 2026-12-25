// The local ports with a way of their own, beside the one all programs share.
import { Ports, type Port } from "app-native";
import { change, changing } from "./settings";
import { state } from "./state";

/** A port while it is put in. */
export interface PortDraft {
  /** The number it had, or `null` for a new one. */
  old: number | null;
  port: string;
  target: string;
  note: string;
}

/** A number few programs take, for the first; the next ones count on. */
const FIRST_PORT = 7901;

const [ports, setPorts] = state<Port[]>([]);
/** What one can lead to. */
const [portTargets, setPortTargets] = state<string[]>([]);
const [portDraft, setPortDraft] = state<PortDraft | null>(null);
export { portDraft, ports, portTargets };

/** Reads them anew: groups and subscriptions change their names on other pages. */
export async function loadPorts() {
  const [list, targets] = await Promise.all([Ports.list(), Ports.targets()]);
  setPorts(list);
  setPortTargets(targets);
}

export function newPort() {
  const port = String(Math.max(FIRST_PORT - 1, ...ports().map((p) => p.port)) + 1);
  setPortDraft({ old: null, port, target: "", note: "" });
}

export const editPort = (of: Port) => setPortDraft({ ...of, old: of.port, port: String(of.port) });
export const closePort = () => setPortDraft(null);
export const changePort = (part: Partial<PortDraft>) => {
  const now = portDraft();
  if (now) setPortDraft({ ...now, ...part });
};

export async function savePort() {
  const now = portDraft();
  if (!now || changing()) return;
  const { old, port, target, note } = now;
  if (await act(() => Ports.save(old, { port: Number(port), target, note }))) closePort();
}

export const removePort = (port: number) => act(() => Ports.remove(port));

const act = (action: () => Promise<unknown>) =>
  change("ports", async () => {
    await action();
    await loadPorts();
  });
