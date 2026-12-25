// The networks with a mode or a way of their own, as the window shows them.
import { Networks, type Network } from "app-native";
import { change, changing } from "./settings";
import { state } from "./state";
import { confirm, confirmDiscard } from "./ui/dialog";
import { glide } from "./ui/motion";

const [networks, setNetworks] = state<Network[]>([]);
/** The router of the network this Mac is on, or `null` without one. */
const [currentRouter, setCurrentRouter] = state<string | null>(null);
/** The network that is put in or changed. */
const [networkDraft, setNetworkDraft] = state<Network | null>(null);
/** The group whose member a network changes, by the name it has now. */
const [mainGroup, setMainGroup] = state("PROXY");
export { currentRouter, mainGroup, networkDraft, networks };

export async function loadNetworks() {
  const list = await Networks.list();
  setNetworks(list.networks);
  setCurrentRouter(list.current ?? null);
  setMainGroup(list.group);
}

export const isKnown = (router: string) => networks().some((n) => n.router === router);
/** The draft as it was when it opened. */
let opened = "";

async function open(next: Network) {
  if (!(await leaveNetwork())) return;
  opened = JSON.stringify(next);
  glide();
  setNetworkDraft(next);
}

export const editNetwork = (of: Network) => open({ ...of });
/** For the network this Mac is on, which has none yet. */
export async function newNetwork() {
  const router = currentRouter();
  if (router) await open({ router, name: "", mode: "", target: "" });
}
export const closeNetwork = () => {
  glide();
  setNetworkDraft(null);
};
/** Closes the draft, after asking when something in it would be lost; whether it is closed. */
export async function leaveNetwork(): Promise<boolean> {
  const now = networkDraft();
  if (!now) return true;
  const isChanged = JSON.stringify(now) !== opened;
  if (isChanged && !(await confirmDiscard(now.name ? `网络「${now.name}」` : "新网络"))) return false;
  closeNetwork();
  return true;
}
export const changeNetwork = (part: Partial<Network>) => {
  const now = networkDraft();
  if (now) setNetworkDraft({ ...now, ...part });
};

export async function saveNetwork() {
  const now = networkDraft();
  if (now && !changing() && (await act(() => Networks.save(now)))) closeNetwork();
}

/** One can only be made while this Mac is on it, so it does not go without asking. */
export async function removeNetwork(of: Network) {
  const isCurrent = of.router === currentRouter();
  const goOn = await confirm({
    title: `删除网络「${of.name}」？`,
    description: isCurrent
      ? "原来的模式和线路会立即恢复。"
      : "以后要连上这个网络才能重新设置，也可以在设置的“备份”中恢复。",
    action: "删除",
  });
  // What was typed for it goes along.
  if (goOn && (await act(() => Networks.remove(of.router))) && networkDraft()?.router === of.router) closeNetwork();
}

const act = (action: () => Promise<unknown>) =>
  change("networks", async () => {
    await action();
    await loadNetworks();
  });
