// Where traffic goes, in one color each on all pages: through a node, straight on, or nowhere.
import { View } from "nsh";

export type Way = "node" | "direct" | "blocked";

export const WAY = { node: "bg-primary", direct: "bg-direct", blocked: "bg-destructive" };

/** The mark beside the name of where it goes, which says the same in words. `off` for a way that does not
 * count for now. */
export const WayMark = (props: { of: Way; off?: boolean }) => (
  <View class={`size-2 shrink-0 rounded-full ${props.off ? "bg-amount/55" : WAY[props.of]}`} />
);
