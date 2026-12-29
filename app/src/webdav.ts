// Backups on a server of the user's: where they go, and those that go there by themselves.
import { cleanup } from "nsh";
import { Webdav, type WebdavPlace } from "app-native";
import { state } from "./state";

/** Whether one is due is looked up this often; when, the place says. */
const LOOK_MS = 10 * 60_000;
/** The kernel, which may be the only way there, comes first. */
const FIRST_LOOK_MS = 60_000;

const [place, setPlace] = state<WebdavPlace | null>(null);
export { place };

export const loadPlace = async () => setPlace(await Webdav.get());

/** Sends one when it is time, while the caller lives. What fails is in the place, and tried again later. */
export function keepBackingUp() {
  let busy = false;
  const look = async () => {
    if (busy) return;
    busy = true;
    await Webdav.backUpIfDue().catch(() => {});
    await loadPlace().catch(() => {});
    busy = false;
  };
  const first = setTimeout(look, FIRST_LOOK_MS);
  const timer = setInterval(look, LOOK_MS);
  cleanup(() => {
    clearTimeout(first);
    clearInterval(timer);
  });
}
