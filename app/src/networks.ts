// The networks with a mode or a way of their own, as the window shows them.
import { Networks, type Network } from "app-native";
import { newDraft } from "./drafts";
import { t } from "./i18n";
import { change, changing } from "./settings";
import { state } from "./state";
import { confirm } from "./ui/dialog";
import { glide } from "./ui/motion";

const [networks, setNetworks] = state<Network[]>([]);
/** The router of the network this Mac is on, or `null` without one. */
const [currentRouter, setCurrentRouter] = state<string | null>(null);
/** The group whose member a network changes, by the name it has now. */
const [mainGroup, setMainGroup] = state("PROXY");
/** The network that is put in or changed. */
const form = newDraft<Network>(
  (d) => (d.name ? t("networks.network", { name: d.name }) : t("networks.newNetwork")),
  glide,
);
export const { now: networkDraft, change: changeNetwork, leave: leaveNetwork, close: closeNetwork } = form;
export { currentRouter, mainGroup, networks };

export async function loadNetworks() {
  const list = await Networks.list();
  setNetworks(list.networks);
  setCurrentRouter(list.current ?? null);
  setMainGroup(list.group);
}

export const isKnown = (router: string) => networks().some((n) => n.router === router);
export const editNetwork = (of: Network) => form.open({ ...of });
/** For the network this Mac is on, which has none yet. */
export async function newNetwork() {
  const router = currentRouter();
  if (router) await form.open({ router, name: "", mode: "", target: "" });
}
export async function saveNetwork() {
  const now = networkDraft();
  if (now && !changing() && (await act(() => Networks.save(now)))) closeNetwork();
}

/** One can only be made while this Mac is on it, so it does not go without asking. */
export async function removeNetwork(of: Network) {
  const isCurrent = of.router === currentRouter();
  const goOn = await confirm({
    title: t("networks.askRemove", { name: of.name }),
    description: isCurrent ? t("networks.askRemoveNow") : t("networks.askRemoveDetail"),
    action: t("common.delete"),
  });
  // What was typed for it goes along.
  if (goOn && (await act(() => Networks.remove(of.router))) && networkDraft()?.router === of.router) closeNetwork();
}

const act = (action: () => Promise<unknown>) =>
  change("networks", async () => {
    await action();
    await loadNetworks();
  });
