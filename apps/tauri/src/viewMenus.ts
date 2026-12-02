/**
 * View menus: `menu-item` components with a `view` param, drawn in a menu bar at the top of that
 * editor instead of the native menu. Keeps the window menu thin and view commands in their view.
 */

import type { BindingDto } from "./bindings";

/** A `menu-item` contribution as the webview receives it. */
export type MenuItemContribution = {
  commandId: string;
  label: string;
  menu: string;
  order: number;
  /** Editor component id whose view menu shows the item; absent for the native menu. */
  view?: string | null;
};

export type ViewMenuItem = {
  commandId: string;
  label: string;
  /** Shortcut text from the bindings table ("Ctrl+Shift+Q"), if bound. */
  shortcut: string | null;
};

export type ViewMenu = { title: string; items: ViewMenuItem[] };

const KEY_LABELS: Record<string, string> = {
  " ": "Space",
  space: "Space",
  escape: "Esc",
  esc: "Esc",
  enter: "Enter",
  return: "Enter",
  tab: "Tab",
  backspace: "Backspace",
  delete: "Delete",
  del: "Delete",
  arrowup: "Up",
  up: "Up",
  arrowdown: "Down",
  down: "Down",
  arrowleft: "Left",
  left: "Left",
  arrowright: "Right",
  right: "Right",
  home: "Home",
  end: "End",
  pageup: "PageUp",
  page_up: "PageUp",
  pagedown: "PageDown",
  page_down: "PageDown",
};

const MODIFIER_ORDER = ["ctrl", "alt", "shift", "logo"] as const;
const MODIFIER_LABELS: Record<(typeof MODIFIER_ORDER)[number], string> = {
  ctrl: "Ctrl",
  alt: "Alt",
  shift: "Shift",
  logo: "Meta",
};

function modifierName(name: string): (typeof MODIFIER_ORDER)[number] | null {
  switch (name.toLowerCase()) {
    case "ctrl":
    case "control":
      return "ctrl";
    case "alt":
      return "alt";
    case "shift":
      return "shift";
    case "logo":
    case "super":
    case "meta":
    case "cmd":
    case "command":
      return "logo";
    default:
      return null;
  }
}

/** Shortcut text for a binding: modifiers in a fixed order, then the key ("Ctrl+Shift+Q"). */
export function chordLabel(binding: Pick<BindingDto, "key" | "modifiers">): string {
  const present = new Set(binding.modifiers.map(modifierName));
  const parts = MODIFIER_ORDER.filter((m) => present.has(m)).map((m) => MODIFIER_LABELS[m]);
  const key = binding.key.trim().toLowerCase();
  const label =
    KEY_LABELS[key] ?? (/^f\d+$/.test(key) ? key.toUpperCase() : key.length === 1 ? key.toUpperCase() : binding.key);
  return [...parts, label].join("+");
}

/**
 * The view menus of one editor component: its items grouped by menu title (menus in order of
 * their first item's `order`, then title), items by `order` then command id.
 */
export function viewMenusFor(
  viewId: string,
  items: readonly MenuItemContribution[],
  bindings: readonly BindingDto[],
): ViewMenu[] {
  const mine = items
    .filter((item) => item.view === viewId)
    .sort((a, b) => a.order - b.order || a.commandId.localeCompare(b.commandId));
  const menus = new Map<string, { first: number; items: ViewMenuItem[] }>();
  for (const item of mine) {
    const binding = bindings.find((b) => b.command === item.commandId);
    const entry = menus.get(item.menu) ?? { first: item.order, items: [] };
    entry.items.push({
      commandId: item.commandId,
      label: item.label,
      shortcut: binding ? chordLabel(binding) : null,
    });
    menus.set(item.menu, entry);
  }
  return [...menus.entries()]
    .sort(([ta, a], [tb, b]) => a.first - b.first || ta.localeCompare(tb))
    .map(([title, entry]) => ({ title, items: entry.items }));
}
