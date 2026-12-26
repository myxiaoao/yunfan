// Long lists, and their rows. A row with a `menu` opens it at a press of the second button too.
import { List as BaseList, signal, split, Text, View, type ContextMenuEvent, type JSX, type ListProps } from "nsh";
import { Menu, type MenuItem } from "nsh/desktop";
import { Icon } from "./icon";
import { POPUP } from "./menu";
import { TINT } from "./motion";

/** It has a surface of its own, as many lines of text over the light would be hard to read. `titled` is for one
 * with titles that stay at its top: they have a line already, which marks the edge. */
export function List<T>(props: Omit<ListProps<T>, "class"> & { titled?: boolean }) {
  const [own, rest] = split(props, ["titled"]);
  return (
    <BaseList
      class={`flex-1 bg-background ${own.titled ? "" : "border-t border-border"}`}
      {...(rest as ListProps<T>)}
    />
  );
}

/** Holds a long list in a dialog, which scrolls by itself. */
export function Framed(props: { children?: JSX.Element }) {
  return <View class="h-72 min-h-0 shrink overflow-hidden rounded-lg border border-border">{props.children}</View>;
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

/** The line of one thing in an order that the user makes, by dragging it past others. What it does has to
 * be in its menu too: the keyboard and screen readers do not drag. */
export function MovableRow(props: {
  /** Tells it from the others. */
  id: string;
  testID?: string;
  /** What follows the pointer. */
  name: string;
  /** Whether it keeps its place, though others go past it. */
  still?: boolean;
  menu?: MenuItem[];
  /** The one with this `id` was let go before this one, or after it. */
  onMove: (id: string, isAfter: boolean) => void;
  children?: JSX.Element;
}) {
  /** Where the one that is over it would go. */
  const line = signal<"top-0" | "bottom-0" | null>(null);
  return (
    <View
      testID={props.testID}
      dragValue={props.still ? undefined : props.id}
      dragPreview={
        <View class={`${POPUP} px-3 py-1.5`}>
          <Text class="text-sm font-medium text-popover-foreground">{props.name}</Text>
        </View>
      }
      canDrop={(id) => id !== props.id}
      onDragOver={({ y, height }) => line.set(y > height / 2 ? "bottom-0" : "top-0")}
      onDragLeave={() => line.set(null)}
      onDrop={({ value, y, height }) => {
        line.set(null);
        props.onMove(String(value), y > height / 2);
      }}
      onContextMenu={props.menu ? popup(() => props.menu ?? []) : undefined}
      class={`flex-row items-center gap-3 py-1 ps-3 pe-4 hover:bg-muted data-dragging:opacity-50 ${TINT}`}
    >
      <If when={line()}>{(side) => <View class={`absolute inset-x-0 h-0.5 bg-primary ${side()}`} />}</If>
      <Icon name="grip" class={props.still ? "opacity-0" : "tint-muted-foreground"} />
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
