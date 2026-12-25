// A menu at the control that opens it. Its items are those of `nsh/desktop`, so the tray, the menu
// bar and the window can share them. To choose a value there is `Select`.
import { Text, View } from "nsh";
import { Menu, MenuItem as Item, MenuSeparator, Submenu } from "nsh/base";
import type { MenuItem } from "nsh/desktop";
import { FOCUS_RING, SIZE, SURFACE } from "./button";
import { Icon } from "./icon";
import { POP, PRESS, PRESS_ICON } from "./motion";

/** The surface of everything that pops up. */
export const POPUP = "rounded-lg border border-border bg-popover p-1 shadow-lg";
export const POPUP_ITEM = "rounded-sm px-2 py-1.5 hover:bg-accent focus:bg-accent disabled:opacity-50";

interface DropdownProps {
  items: MenuItem[];
  /** What the control says; without it, it is an icon and needs `accessibilityLabel`. */
  label?: string;
  accessibilityLabel?: string;
  disabled?: boolean;
  testID?: string;
}

export function Dropdown(props: DropdownProps) {
  const look = () =>
    props.label
      ? `flex-row gap-1 ${SURFACE.secondary} ${SIZE.md} pe-2 ${PRESS}`
      : `size-8 justify-center rounded-md ${SURFACE.ghost} ${PRESS_ICON}`;
  return (
    <Menu
      align="end"
      offset={4}
      {...POP}
      popupClass={`min-w-40 ${POPUP} ${POP.popupClass}`}
      trigger={
        <View
          role="button"
          testID={props.testID}
          accessibilityLabel={props.accessibilityLabel}
          disabled={props.disabled}
          class={`items-center disabled:opacity-50 ${look()} ${FOCUS_RING}`}
        >
          <If when={props.label} else={<Icon name="ellipsis" class="tint-secondary-foreground" />}>
            {(label) => (
              <>
                <Text class="text-sm text-secondary-foreground">{label()}</Text>
                <Icon name="chevronDown" />
              </>
            )}
          </If>
        </View>
      }
    >
      <Each of={props.items} key="index">
        {(item) => <Entry of={item()} />}
      </Each>
    </Menu>
  );
}

function Entry(props: { of: MenuItem }) {
  const action = () => ("type" in props.of ? null : props.of);
  return (
    <If when={action()} else={<MenuSeparator class="mx-1 my-1 h-px bg-border" />}>
      {(item) => (
        <If when={item().submenu} else={<Choosable of={item()} />}>
          {(items) => (
            <Submenu
              disabled={item().disabled}
              trigger={
                <Item class={`flex-row items-center gap-2 ${POPUP_ITEM}`}>
                  <Text class="flex-1 text-sm text-popover-foreground">{item().label}</Text>
                  <Icon name="chevronRight" />
                </Item>
              }
            >
              <Each of={items().filter((i): i is MenuItem => !!i)} key="index">
                {(inner) => <Entry of={inner()} />}
              </Each>
            </Submenu>
          )}
        </If>
      )}
    </If>
  );
}

type Action = Exclude<MenuItem, { type: "separator" }>;

function Choosable(props: { of: Action }) {
  const item = () => props.of;
  return (
    <Item
      role={item().checked === undefined ? undefined : "menuitemcheckbox"}
      checked={item().checked}
      disabled={item().disabled}
      destructive={item().destructive}
      onSelect={() => item().onSelect?.()}
      class={`group flex-row items-center gap-3 ${POPUP_ITEM}`}
    >
      <Text class="flex-1 text-sm text-popover-foreground group-data-destructive:text-destructive">{item().label}</Text>
      {/* At the end, as in `Select`: before the text it would push this one in, and not its neighbours. */}
      <If when={item().checked !== undefined}>
        <Icon name="check" class="tint-popover-foreground opacity-0 group-checked:opacity-100" />
      </If>
    </Item>
  );
}
