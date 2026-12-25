// The other devices of the network that use the proxy, as the window shows them.
import { Devices, type Device } from "app-native";
import { message } from "./kernel";
import { state } from "./state";

const [devices, setDevices] = state<Device[] | null>(null);
const [devicesProblem, setDevicesProblem] = state("");
const [savingDevice, setSavingDevice] = state(false);
export { devices, devicesProblem, savingDevice };

export async function loadDevices() {
  try {
    setDevices(await Devices.list());
  } catch (e) {
    setDevices(devices() ?? []);
    setDevicesProblem(message(e));
  }
}

/** Keeps what the user says of a device; whether it could. */
export async function saveDevice(of: Device, part: { name?: string; target?: string }): Promise<boolean> {
  if (savingDevice()) return false;
  setSavingDevice(true);
  setDevicesProblem("");
  try {
    await Devices.save(of.key, part.name ?? of.name, part.target ?? of.target);
    await loadDevices();
    return true;
  } catch (e) {
    setDevicesProblem(message(e));
    return false;
  } finally {
    setSavingDevice(false);
  }
}

/** What to call one: its name, or its address. */
export const titleOf = (d: Device) => d.name || d.ip || d.key;

/** What to call the device a connection is from; empty for this Mac. */
export function deviceAt(source: string): string {
  const ip = source.slice(0, source.lastIndexOf(":"));
  const found = devices()?.find((d) => d.ip === ip);
  return found ? titleOf(found) : "";
}
