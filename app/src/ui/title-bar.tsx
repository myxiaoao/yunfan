// The top of the window, drawn by the app around the system's window buttons: each side has its part.
import { View, type JSX } from "nsh";
import { TitleBar as BaseTitleBar } from "nsh/base";
import type { WindowOptions } from "nsh/desktop";

/** Of a window with a `Toolbar`: as tall as it, with the buttons as far from the side as from the top. */
export const TITLE_BAR: WindowOptions["titleBar"] = { style: "hidden", height: 52, controlsOffset: { x: 19, y: 19 } };

/** What a page is worked with, in the first row of the window. `narrow` is that of a narrow `Page`,
 * so both start at one line. */
export function Toolbar(props: { narrow?: boolean; children?: JSX.Element }) {
  return (
    <BaseTitleBar class="h-13 items-center">
      <View class={`flex-1 flex-row items-center gap-2 px-4 ${props.narrow ? "mx-auto max-w-2xl" : ""}`}>
        {props.children}
      </View>
    </BaseTitleBar>
  );
}

/** The side of the window that stays while its pages change. The window's material shows through it. */
export function SideBar(props: { compact: boolean; children?: JSX.Element }) {
  return (
    <View class={`border-e border-border bg-sidebar/60 ${props.compact ? "w-24" : "w-56"}`}>
      <BaseTitleBar class="h-13" />
      <View class={`flex-1 gap-6 pb-3 ${props.compact ? "px-1.5" : "px-3"}`}>{props.children}</View>
    </View>
  );
}
