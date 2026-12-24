// A menu at the control that opens it. Its items are those of `nsh/desktop`, so the tray, the menu
// bar and the window can share them.
import { Text, View } from "nsh";
import { Menu, MenuItem as Item, MenuSeparator, Submenu } from "nsh/base";
import type { MenuItem } from "nsh/desktop";
import { FOCUS_RING, SECONDARY } from "./button";
import { Icon } from "./icon";

/** The surface of everything that pops up. */
export const POPUP = "rounded-lg border border-border bg-popover p-1 shadow-lg";
export const POPUP_ITEM = "rounded-md px-2 py-1.5 hover:bg-accent focus:bg-accent disabled:opacity-50";

const QUIET = "hover:bg-secondary-hover active:bg-secondary-active aria-expanded:bg-secondary-active";

interface DropdownProps {
  items: MenuItem[];
  /** What the control says; without it, it is an icon and needs `accessibilityLabel`. */
  label?: string;
  accessibilityLabel?: string;
  /** In a row of many, where a filled control on each would drown what they are about. */
  quiet?: boolean;
  disabled?: boolean;
  testID?: string;
}

export function Dropdown(props: DropdownProps) {
  return (
    <Menu
      align="end"
      offset={4}
      popupClass={`min-w-40 transition-opacity duration-100 ${POPUP}`}
      popupStartingClass="opacity-0"
      popupEndingClass="opacity-0"
      trigger={
        <View
          role="button"
          testID={props.testID}
          accessibilityLabel={props.accessibilityLabel}
          disabled={props.disabled}
          class={`flex-row items-center gap-1 rounded-md py-1.5 transition-colors duration-100 disabled:opacity-50 ${props.label ? "pr-2 pl-3" : "px-2"} ${props.quiet ? QUIET : SECONDARY} ${FOCUS_RING}`}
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
      role={item().checked === undefined ? undefined : "menuitemradio"}
      checked={item().checked}
      disabled={item().disabled}
      destructive={item().destructive}
      onSelect={() => item().onSelect?.()}
      indicatorClass="w-4 opacity-0 checked:opacity-100"
      indicator={item().checked === undefined ? undefined : <Icon name="check" class="tint-popover-foreground" />}
      class={`group flex-row items-center gap-2 ${POPUP_ITEM}`}
    >
      <Text class="text-sm text-popover-foreground group-data-destructive:text-destructive">{item().label}</Text>
    </Item>
  );
}
