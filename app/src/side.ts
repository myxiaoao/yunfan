// Whether the sidebar shows the names beside the icons and all of the state, or only takes a little room.
import { Storage, windowSize } from "nsh";
import { state } from "./state";
import { glide } from "./ui/motion";

/** Where it is stored that the user folded it. */
const FOLDED = "sidebar.folded";
/** The window's size that holds the names beside the icons, and all of the state below them. */
const ROOM = { width: 900, height: 590 };

const [folded, setFolded] = state(false);
void Storage.getItem(FOLDED).then(
  (stored) => setFolded(stored != null),
  () => {},
);

/** Whether there is room for all of it, so that folding it is up to the user. */
export const hasRoom = () => windowSize().width >= ROOM.width && windowSize().height >= ROOM.height;
export const isCompact = () => !hasRoom() || folded();

export function flipSidebar() {
  glide();
  setFolded(!folded());
  (folded() ? Storage.setItem(FOLDED, "1") : Storage.removeItem(FOLDED)).catch(() => {});
}
