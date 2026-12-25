// The networks with a mode or a way of their own, as the window shows them.
import { Networks, type Network } from "app-native";
import { change, changing } from "./settings";
import { state } from "./state";

const [networks, setNetworks] = state<Network[]>([]);
/** The router of the network this Mac is on, or `null` without one. */
const [currentRouter, setCurrentRouter] = state<string | null>(null);
/** The network that is put in or changed. */
const [networkDraft, setNetworkDraft] = state<Network | null>(null);
export { currentRouter, networkDraft, networks };

export async function loadNetworks() {
  const list = await Networks.list();
  setNetworks(list.networks);
  setCurrentRouter(list.current ?? null);
}

export const isKnown = (router: string) => networks().some((n) => n.router === router);
export const editNetwork = (of: Network) => setNetworkDraft({ ...of });
/** For the network this Mac is on, which has none yet. */
export function newNetwork() {
  const router = currentRouter();
  if (router) setNetworkDraft({ router, name: "", mode: "", target: "" });
}
export const closeNetwork = () => setNetworkDraft(null);
export const changeNetwork = (part: Partial<Network>) => {
  const now = networkDraft();
  if (now) setNetworkDraft({ ...now, ...part });
};

export async function saveNetwork() {
  const now = networkDraft();
  if (now && !changing() && (await act(() => Networks.save(now)))) closeNetwork();
}

export const removeNetwork = (router: string) => act(() => Networks.remove(router));

const act = (action: () => Promise<unknown>) =>
  change("networks", async () => {
    await action();
    await loadNetworks();
  });
