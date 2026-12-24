// The top of the window, drawn by the app around the system's window buttons.
import { View, type JSX } from "nsh";
import { TitleBar as BaseTitleBar } from "nsh/base";
import type { WindowOptions } from "nsh/desktop";

/** Of a window with a `TitleBar`: as tall as it, with the buttons as far from the side as from the top. */
export const TITLE_BAR: WindowOptions["titleBar"] = { style: "hidden", height: 52, controlsOffset: { x: 19, y: 19 } };

export function TitleBar(props: { children?: JSX.Element }) {
  return (
    <BaseTitleBar class="mb-2 h-13 items-center">
      <View class="flex-1 flex-row items-center gap-4 px-4">{props.children}</View>
    </BaseTitleBar>
  );
}
