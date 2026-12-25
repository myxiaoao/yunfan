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
export { checking, checkProblem, checkShown, found };

export const closeCheck = () => setCheckShown(false);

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
