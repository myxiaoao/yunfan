// What pages are laid out with.
import { Scroll, signal, View, type JSX, type ViewRef } from "nsh";
import { t } from "../i18n";
import { Button } from "./button";
import { Label } from "./label";
import { fading } from "./light";
import { DAWN } from "./motion";
import { PageAround } from "./sight";

/** How far what scrolls fades out where no line marks its edge. */
export const FADE = { start: 12 };

/** Milliseconds between two looks at what a scroll left in sight. */
const LOOK_MS = 100;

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
 * window. `fill` lets what grows in it reach the end of the window. */
export function Page(props: { narrow?: boolean; fill?: boolean; children?: JSX.Element }) {
  const view = signal<ViewRef>();
  const scrolls = signal(0);
  const scrolled = () => scrolls.update((n) => n + 1);
  return (
    <PageAround.Provider value={{ view, scrolls }}>
      <Scroll
        ref={view}
        class="flex-1"
        contentClass={`gap-3 px-4 pb-4 ${props.fill ? "min-h-full" : ""} ${props.narrow ? "mx-auto w-full max-w-4xl" : ""}`}
        fadingEdgeLength={FADE}
        scrollEventThrottle={LOOK_MS}
        onScroll={scrolled}
        onScrollEnd={scrolled}
      >
        {props.children}
      </Scroll>
    </PageAround.Provider>
  );
}

/** Cards on a grid of four columns, or of two where there is no room for four. One can take two: `col-span-2`. */
export function Board(props: { wide: boolean; children?: JSX.Element }) {
  return <View class={`grid gap-3 ${props.wide ? "grid-cols-4" : "grid-cols-2"}`}>{props.children}</View>;
}

/** Cards beside each other, which share the width by their `class`. */
export function Beside(props: { children?: JSX.Element }) {
  return <View class="flex-row gap-3">{props.children}</View>;
}

/** A list of things, and beside it the one of them that shows in full. Each scrolls by itself. */
export function Halves(props: { list: JSX.Element; children?: JSX.Element }) {
  return (
    <View class="min-h-0 flex-1 flex-row border-t border-border bg-background">
      <Scroll class="w-52 shrink-0 border-e border-border bg-canvas" contentClass="gap-2 p-2">
        {props.list}
      </Scroll>
      <Scroll class="min-w-0 flex-1" contentClass="gap-4 p-4" fadingEdgeLength={FADE}>
        {props.children}
      </Scroll>
    </View>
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
