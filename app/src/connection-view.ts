// What the page of the connections shows, which other pages lead to.
import { signal } from "nsh";
import { openPage } from "./navigation";
import { inField } from "./search";

export type Shown = "open" | "closed" | "traffic" | "devices";
export const view = signal<Shown>("open");
export const search = signal("");

/** Shows the connections of one device, or program. */
export function showMaker(name: string) {
  search.set(inField("app", name));
  view.set("open");
  openPage("connections");
}

export function showDevices() {
  view.set("devices");
  openPage("connections");
}
