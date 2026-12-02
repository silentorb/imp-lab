import { describe, expect, test } from "bun:test";
import type { BindingDto } from "./bindings";
import { chordLabel, viewMenusFor, type MenuItemContribution } from "./viewMenus";

describe("chordLabel", () => {
  test("orders modifiers and names keys", () => {
    expect(chordLabel({ key: "q", modifiers: ["shift", "ctrl"] })).toBe("Ctrl+Shift+Q");
    expect(chordLabel({ key: "space", modifiers: [] })).toBe("Space");
    expect(chordLabel({ key: "f5", modifiers: ["alt"] })).toBe("Alt+F5");
  });
});

describe("viewMenusFor", () => {
  const items: MenuItemContribution[] = [
    { commandId: "play.start", label: "Start", menu: "Play", order: 10 },
    { commandId: "sketch.b", label: "B", menu: "Process", order: 20, view: "sketch.editor" },
    { commandId: "sketch.a", label: "A", menu: "Process", order: 10, view: "sketch.editor" },
    { commandId: "sketch.c", label: "C", menu: "Edit", order: 30, view: "sketch.editor" },
    { commandId: "other.x", label: "X", menu: "Process", order: 0, view: "other.editor" },
  ];
  const bindings: BindingDto[] = [{ command: "sketch.a", key: "q", modifiers: [] }];

  test("keeps only the view's items, grouped and ordered, with shortcuts", () => {
    expect(viewMenusFor("sketch.editor", items, bindings)).toEqual([
      {
        title: "Process",
        items: [
          { commandId: "sketch.a", label: "A", shortcut: "Q" },
          { commandId: "sketch.b", label: "B", shortcut: null },
        ],
      },
      { title: "Edit", items: [{ commandId: "sketch.c", label: "C", shortcut: null }] },
    ]);
  });

  test("a view with no items has no menus", () => {
    expect(viewMenusFor("none", items, bindings)).toEqual([]);
  });
});
