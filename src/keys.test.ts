import { describe, expect, it } from "vitest";
import { KEYS, isKey, keyLabel } from "./keys";

const press = (key: string, mods: { ctrl?: boolean; meta?: boolean; alt?: boolean; shift?: boolean } = {}) => ({
  key,
  ctrlKey: mods.ctrl ?? false,
  metaKey: mods.meta ?? false,
  altKey: mods.alt ?? false,
  shiftKey: mods.shift ?? false,
});

describe("the table of the keys (#72)", () => {
  it("matches a key with exactly its modifiers, Strg or ⌘ alike", () => {
    expect(isKey("find", press("f", { ctrl: true }))).toBe(true);
    expect(isKey("find", press("F", { meta: true, shift: true }))).toBe(true);
    expect(isKey("find", press("f"))).toBe(false);
    expect(isKey("focus", press("f"))).toBe(true);
    expect(isKey("focus", press("f", { ctrl: true }))).toBe(false);
    expect(isKey("back", press("ArrowLeft", { alt: true }))).toBe(true);
    expect(isKey("back", press("ArrowLeft"))).toBe(false);
    expect(isKey("remove", press("Delete"))).toBe(true);
    expect(isKey("remove", press("Backspace"))).toBe(true);
    expect(isKey("larger", press("=", { ctrl: true }))).toBe(true);
  });

  it("names the keys for Windows and the Mac", () => {
    expect(keyLabel(KEYS.quickSearch, false)).toBe("Strg+K");
    expect(keyLabel(KEYS.quickSearch, true)).toBe("⌘K");
    expect(keyLabel(KEYS.back, false)).toBe("Alt+←");
    expect(keyLabel(KEYS.remove, false)).toBe("Entf");
    expect(keyLabel(KEYS.remove, true)).toBe("⌫");
    expect(keyLabel(KEYS.larger, false)).toBe("Strg++");
    expect(keyLabel(KEYS.answer, false)).toBe("1…9");
    expect(keyLabel(KEYS.large, false)).toBe("Leertaste");
  });

  it("gives every entry what it does and where", () => {
    for (const entry of Object.values(KEYS)) {
      expect(entry.what.length).toBeGreaterThan(0);
      expect(entry.where.length).toBeGreaterThan(0);
    }
  });
});
