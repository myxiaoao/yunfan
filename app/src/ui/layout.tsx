// What pages are laid out with.
import { Scroll, View, type JSX } from "nsh";
import { t } from "../i18n";
import { Button } from "./button";
import { Label } from "./label";
import { fading } from "./light";
import { DAWN } from "./motion";

/** How far what scrolls fades out where no line marks its edge. */
export const FADE = { start: 12 };

/** One light at the top right, and a little of it along all of the top. */
const LIGHT = `bg-[radial-gradient(farthest-side_at_80%_0%,${fading("glow", 100)})]`;
const SHINE = `bg-[linear-gradient(to_bottom,${fading("glow", 40)})]`;

/** What pages stand on: open water, with the light over it at the top. It lies still, as pages scroll over
 * it, and is brighter when `lit`. */
export function Stage(props: { lit: boolean; children?: JSX.Element }) {
  return (
    <View class="min-w-0 flex-1 overflow-hidden bg-canvas">
      <View class={`absolute inset-x-0 top-0 h-72 ${DAWN} ${props.lit ? "" : "opacity-50"}`}>
        <View class={`absolute inset-0 ${SHINE}`} />
        <View class={`absolute inset-0 ${LIGHT}`} />
      </View>
      {props.children}
    </View>
  );
}

/** A page that scrolls as a whole. `narrow` keeps what belongs together in reach of the eye in a wide
 * window. */
export function Page(props: { narrow?: boolean; children?: JSX.Element }) {
  return (
    <Scroll
      class="flex-1"
      contentClass={`gap-3 px-4 pb-4 ${props.narrow ? "mx-auto w-full max-w-2xl" : ""}`}
      fadingEdgeLength={FADE}
    >
      {props.children}
    </Scroll>
  );
}

/** What stands between the first row of a page and a list, `when` there is any. */
export function Above(props: { when: boolean; children?: JSX.Element }) {
  return (
    <If when={props.when}>
      <View class="gap-3 px-4 pb-3">{props.children}</View>
    </If>
  );
}

/** A long part of a dialog, which scrolls by itself. */
export function Tall(props: { children?: JSX.Element }) {
  return (
    <Scroll class="max-h-80 min-h-0 shrink rounded-lg border border-border" contentClass="gap-2 p-3">
      {props.children}
    </Scroll>
  );
}

/** Short things beside each other, in as many columns as there is room for. */
export function Columns(props: { children?: JSX.Element }) {
  return <View class="grid grid-cols-[repeat(auto-fill,minmax(250px,1fr))] gap-x-6 gap-y-1">{props.children}</View>;
}

/** What went wrong; nothing while `text` is empty. */
export function Problem(props: { text: string }) {
  return (
    <If when={props.text}>
      {(text) => (
        <Label tone="danger" class="select-text" live>
          {text()}
        </Label>
      )}
    </If>
  );
}

/** What a page shows when it has nothing, and what to do about it. `onClear` is for a search that found
 * nothing. */
export function Empty(props: { text: string; onClear?: () => void; children?: JSX.Element }) {
  return (
    <View class="items-center gap-3 p-8">
      <Label kind="detail" class="text-center">
        {props.text}
      </Label>
      <If when={props.onClear}>
        {(clear) => <Button testID="clear-search" label={t("ui.clearSearch")} onPress={() => clear()()} />}
      </If>
      {props.children}
    </View>
  );
}
