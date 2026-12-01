import type { MenuEntry } from "./bindings";
import type { KeyId } from "./keys";

// The menu bar of the Mac (#75, src-tauri/src/menu.rs): each entry of the app runs the same code as its key. The window
// keeps one action per entry; the keys of the window ask `handlersOfKeys` for theirs, the menu runs the entry itself.

/** The key of each entry, where it has one in the table of keys (#72). */
export const MENU_KEYS: Record<MenuEntry, KeyId | null> = {
  settings: null,
  import: null,
  back: "back",
  sidebar: "sidebar",
  larger: "larger",
  smaller: "smaller",
  normal: "normal",
};

export type MenuActions = Record<MenuEntry, () => void>;

/** The handler of each key that has an entry in the menu: the very action the entry runs. */
export function handlersOfKeys(actions: MenuActions): Partial<Record<KeyId, () => void>> {
  const handlers: Partial<Record<KeyId, () => void>> = {};
  for (const [entry, key] of Object.entries(MENU_KEYS) as [MenuEntry, KeyId | null][]) {
    if (key) handlers[key] = actions[entry];
  }
  return handlers;
}
