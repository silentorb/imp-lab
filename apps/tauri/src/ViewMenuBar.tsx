/**
 * A view's own menu bar: menus drawn at the top of an editor, sending commands like native menus.
 * Styled after the native menu bar (flat strip, small regular-weight titles).
 */

import { Menu, UnstyledButton } from "@mantine/core";
import type { ViewMenu } from "./viewMenus";
import classes from "./ViewMenuBar.module.css";

type Props = {
  menus: readonly ViewMenu[];
  /** Runs a command through Lab's command path (the active editor gets it first). */
  onCommand: (commandId: string) => void;
};

export function ViewMenuBar({ menus, onCommand }: Props) {
  if (menus.length === 0) {
    return null;
  }
  return (
    <div className={classes.bar} role="menubar">
      {menus.map((menu) => (
        <Menu
          key={menu.title}
          position="bottom-start"
          offset={0}
          shadow="sm"
          withinPortal
          classNames={{ dropdown: classes.dropdown, item: classes.item }}
        >
          <Menu.Target>
            <UnstyledButton className={classes.title}>{menu.title}</UnstyledButton>
          </Menu.Target>
          <Menu.Dropdown>
            {menu.items.map((item) => (
              <Menu.Item
                key={item.commandId}
                onClick={() => onCommand(item.commandId)}
                rightSection={
                  item.shortcut ? <span className={classes.shortcut}>{item.shortcut}</span> : null
                }
              >
                {item.label}
              </Menu.Item>
            ))}
          </Menu.Dropdown>
        </Menu>
      ))}
    </div>
  );
}
