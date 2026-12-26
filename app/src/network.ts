// Whether the network or the node is to blame, when the user asks.
import { Kernel, type NetworkCheck } from "app-native";
import { currentNode } from "./groups";
import { message } from "./kernel";
import { state } from "./state";

/** Whether the window shows the check. */
const [checkShown, setCheckShown] = state(false);
const [checking, setChecking] = state(false);
/** What the last one found, and the node it went through. */
const [found, setFound] = state<(NetworkCheck & { name: string }) | null>(null);
const [checkProblem, setCheckProblem] = state("");
/** Whether it goes on to the sites people use. */
const [sitesShown, setSitesShown] = state(false);
export { sitesShown, checking, checkProblem, checkShown, found };

export function closeCheck() {
  setCheckShown(false);
  setSitesShown(false);
}
export const showSites = () => setSitesShown(true);

/** Shows the check and starts it. */
export async function checkNetwork() {
  setCheckShown(true);
  if (checking()) return;
  setChecking(true);
  setCheckProblem("");
  setFound(null);
  try {
    const name = currentNode()?.name ?? "";
    setFound({ ...(await Kernel.checkNetwork(name)), name });
  } catch (e) {
    setCheckProblem(message(e));
  } finally {
    setChecking(false);
  }
}
