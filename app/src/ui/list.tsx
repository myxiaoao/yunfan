// Long lists, and their rows. A row with a `menu` opens it at a press of the second button too.
import { List as BaseList, split, View, type ContextMenuEvent, type JSX, type ListProps } from "nsh";
import { Menu, type MenuItem } from "nsh/desktop";
import { FADE } from "./layout";
import { TINT } from "./motion";

/** `titled` is for one with titles that stay at its top: their line marks the edge. */
export function List<T>(props: Omit<ListProps<T>, "class"> & { titled?: boolean }) {
  const [own, rest] = split(props, ["titled"]);
  return <BaseList class="flex-1" fadingEdgeLength={own.titled ? undefined : FADE} {...(rest as ListProps<T>)} />;
}

/** Opens these at the pointer. */
export const popup = (items: () => MenuItem[]) => (e: ContextMenuEvent) => void Menu.popup(items(), e.pagePosition);

/** The line of one thing. `nested` is one under a title, `divided` one that a line sets off. */
export function ListRow(props: { nested?: boolean; divided?: boolean; menu?: MenuItem[]; children?: JSX.Element }) {
  return (
    <View
      class={`flex-row items-center gap-3 py-0.5 pe-4 ${props.nested ? "ps-11" : "ps-4"} ${props.divided ? "border-t border-border" : ""} ${props.menu ? `hover:bg-muted ${TINT}` : ""}`}
      onContextMenu={props.menu ? popup(() => props.menu ?? []) : undefined}
    >
      {props.children}
    </View>
  );
}

/** The title over the rows of a group. */
export function ListTitle(props: { menu?: MenuItem[]; children?: JSX.Element }) {
  return (
    <View
      class="flex-row items-center gap-2 border-t border-border bg-background py-1 ps-3 pe-4"
      onContextMenu={props.menu ? popup(() => props.menu ?? []) : undefined}
    >
      {props.children}
    </View>
  );
}

/** What changes a row, in its place. */
export function ListEditor(props: { children?: JSX.Element }) {
  return <View class="gap-2 bg-muted px-4 py-2">{props.children}</View>;
}
