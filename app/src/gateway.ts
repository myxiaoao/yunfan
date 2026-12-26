// This Mac as the gateway of other devices: whether it has what that needs, and a word when its address changes.
import { cleanup, Storage } from "nsh";
import { Gateway, type GatewayState } from "app-native";
import { devices } from "./devices";
import { t } from "./i18n";
import { isRunning } from "./kernel";
import { notify } from "./notify";
import { settings } from "./settings";
import { state } from "./state";

const LOOK_MS = 60_000;
/** A device that had a connection since is there. */
const THERE_MS = 5 * 60_000;
/** Where the address devices were last told is stored, after the router it is for. */
const TOLD = "gateway.address";

const [gateway, setGateway] = state<GatewayState | null>(null);
export { gateway };

export const isGateway = () => settings().share === "gateway" && settings().tun;

export async function lookAtGateway() {
  const now = await Gateway.state();
  setGateway(now);
  if (now.address && now.router) await tellOfAddress(now);
}

/** The devices have the address typed in, so they are offline until somebody types in the new one. */
async function tellOfAddress({ address, router }: GatewayState) {
  const [toldRouter, told] = ((await Storage.getItem(TOLD)) ?? "").split(" ");
  if (toldRouter === router && told === address) return;
  await Storage.setItem(TOLD, `${router} ${address}`);
  // Behind another router are other devices.
  if (toldRouter === router) notify(t("gateway.moved"), t("gateway.movedDetail", { address }), "gateway");
}

/** Looks now and then while the caller lives, also without a window. */
export function keepLookingAtGateway() {
  const timer = setInterval(() => {
    if (isGateway() && isRunning()) void lookAtGateway().catch(() => {});
  }, LOOK_MS);
  cleanup(() => clearInterval(timer));
}

/** The devices that use this Mac now. */
export const devicesThere = () =>
  (devices() ?? []).filter((d) => d.connections > 0 || (d.last != null && Date.now() - d.last < THERE_MS));
