// What pages are laid out with.
import { Scroll, type JSX } from "nsh";
import { Label } from "./label";

/** How far what scrolls fades out where no line marks its edge. */
export const FADE = { start: 12 };

/** A page that scrolls as a whole. `narrow` keeps what belongs together in reach of the eye in a wide
 * window. */
export function Page(props: { narrow?: boolean; children?: JSX.Element }) {
  return (
    <Scroll
      class="flex-1"
      contentClass={`gap-3 px-4 pb-4 ${props.narrow ? "mx-auto w-full max-w-4xl" : ""}`}
      fadingEdgeLength={FADE}
    >
      {props.children}
    </Scroll>
  );
}

/** What went wrong; nothing while `text` is empty. */
export function Problem(props: { text: string }) {
  return (
    <If when={props.text}>
      {(text) => (
        <Label tone="danger" class="select-text">
          {text()}
        </Label>
      )}
    </If>
  );
}

/** What a page shows when it has nothing. */
export function Empty(props: { text: string }) {
  return (
    <Label kind="detail" class="p-8 text-center">
      {props.text}
    </Label>
  );
}
