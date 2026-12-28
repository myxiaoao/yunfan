// The top of the window, drawn by the app around the system's window buttons: each side has its part.
import { View, type JSX } from "nsh";
import { TitleBar as BaseTitleBar } from "nsh/base";
import type { WindowOptions } from "nsh/desktop";
import { Baseline, Label } from "./label";

/** Of a window with a `Toolbar`: as tall as it, with the buttons as far from the side as from the top. */
export const TITLE_BAR: WindowOptions["titleBar"] = { style: "hidden", height: 52, controlsOffset: { x: 19, y: 19 } };

/** The name of a page, what there is to say of all of it, and what is done with it, in the first row of the
 * window. `below` finds and chooses what the page shows, in a row of its own. `narrow` is that of a narrow
 * `Page`, so both start at one line. */
export function Toolbar(props: {
  title: string;
  about?: string;
  narrow?: boolean;
  below?: JSX.Element;
  children?: JSX.Element;
}) {
  const width = () => (props.narrow ? "mx-auto w-full max-w-4xl" : "");
  return (
    <View>
      <BaseTitleBar class="h-13 items-center">
        <View class={`flex-1 flex-row items-center gap-2 px-4 ${width()}`}>
          <Baseline class="flex-1 gap-2">
            <Label kind="page" class="shrink-0">
              {props.title}
            </Label>
            <Label kind="note" class="min-w-0 flex-1 truncate ps-1 tabular-nums">
              {props.about ?? ""}
            </Label>
          </Baseline>
          {props.children}
        </View>
      </BaseTitleBar>
      <If when={props.below}>
        <View class={`flex-row items-center gap-3 px-4 pb-2.5 ${width()}`}>{props.below}</View>
      </If>
    </View>
  );
}

/** The side of the window that stays while its pages change. The window's material shows through it. */
export function SideBar(props: {
  compact: boolean;
  /** The button that folds it. It stands beside those of the window, or below them where they take all of the row. */
  fold?: JSX.Element;
  children?: JSX.Element;
}) {
  return (
    <View class={`border-e border-border bg-sidebar/60 ${props.compact ? "w-24" : "w-56"}`}>
      <BaseTitleBar class="h-13 items-center justify-end px-3">{props.compact ? null : props.fold}</BaseTitleBar>
      <View class={`flex-1 pb-3 ${props.compact ? "gap-3 px-1.5" : "gap-6 px-3"}`}>
        <If when={props.compact && props.fold}>
          <View class="items-center">{props.fold}</View>
        </If>
        {props.children}
      </View>
    </View>
  );
}
