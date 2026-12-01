import { describe, expect, it, vi } from "vitest";
import type { MenuEntry } from "./bindings";
import { KEYS } from "./keys";
import { MENU_KEYS, type MenuActions, handlersOfKeys } from "./menu";

describe("the menu bar of the Mac (#75)", () => {
  const actions = () => Object.fromEntries((Object.keys(MENU_KEYS) as MenuEntry[]).map((entry) => [entry, vi.fn()])) as unknown as MenuActions;

  it("gives every entry with a key the same handler its key runs", () => {
    const own = actions();
    const handlers = handlersOfKeys(own);
    for (const [entry, key] of Object.entries(MENU_KEYS) as [MenuEntry, keyof typeof KEYS | null][]) {
      if (!key) continue;
      expect(KEYS[key], `${entry} names a key of the table`).toBeDefined();
      expect(handlers[key], `${entry} and its key`).toBe(own[entry]);
    }
  });

  it("names a key for back, the sidebar and the three sizes, and none for the entries without one", () => {
    expect(Object.entries(MENU_KEYS).filter(([, key]) => key !== null).map(([entry]) => entry).sort()).toEqual(["back", "larger", "normal", "sidebar", "smaller"]);
    expect(MENU_KEYS.settings).toBeNull();
    expect(MENU_KEYS.import).toBeNull();
  });

  it("calls only the action of the key pressed", () => {
    const own = actions();
    handlersOfKeys(own).sidebar?.();
    expect(own.sidebar).toHaveBeenCalledTimes(1);
    expect(own.larger).not.toHaveBeenCalled();
  });
});
