// What the page of the connections shows, which other pages lead to.
import { signal, windowSize } from "nsh";
import { openPage } from "./navigation";
import { inField } from "./search";

export type Shown = "open" | "closed" | "traffic" | "devices" | "tailnet";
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

export function showTailnet() {
  view.set("tailnet");
  openPage("connections");
}

/** The width of the window that holds four cards beside each other. */
export const ROOM_FOR_FOUR = 1080;
/** The width of the window from which four cards beside each other have room for all they say. */
const ROOM_FOR_ALL = 1280;
/** Four cards stand beside each other, each with little room. */
export const isTight = () => windowSize().width >= ROOM_FOR_FOUR && windowSize().width < ROOM_FOR_ALL;
/** Whether the first page has room for all it can list at once. */
export const showsAll = () => windowSize().width >= ROOM_FOR_FOUR && windowSize().height >= 1300;

/** What the first page lists below its cards, where there is room for one list alone. */
export type Feed = "connections" | "programs" | "week";
export const feed = signal<Feed>("connections");
