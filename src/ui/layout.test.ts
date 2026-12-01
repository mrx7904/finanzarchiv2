import { describe, expect, it } from "vitest";
import { clampWidth, dragStart, readFlag, readNumber, readSize, sizeStep, write } from "./layout";

function memory() {
  const map = new Map<string, string>();
  return { getItem: (key: string) => map.get(key) ?? null, setItem: (key: string, value: string) => void map.set(key, value), removeItem: (key: string) => void map.delete(key) };
}

describe("what the owner fits in a view (#53)", () => {
  it("holds a column between its least and greatest width", () => {
    expect(clampWidth(100, 280, 520)).toBe(280);
    expect(clampWidth(900, 280, 520)).toBe(520);
    expect(clampWidth(400.4, 280, 520)).toBe(400);
    // A window too narrow for the greatest width still keeps the least.
    expect(clampWidth(400, 280, 200)).toBe(280);
  });

  it("starts a drag from the width a column shows where it took more than it was given (#101)", () => {
    // The detail of "Umsätze" given 340 px shows 424 px beside a list at its greatest width: the drag starts at 424.
    expect(dragStart(340, 424, 280, 520)).toBe(424);
    // Wider than its greatest width it starts there, so the first pixel toward it moves nothing back.
    expect(dragStart(340, 700, 280, 520)).toBe(520);
    // A column that shows what it was given, or less, starts from that, as every column did before.
    expect(dragStart(340, 340.4, 280, 520)).toBe(340);
    expect(dragStart(340, 300, 280, 520)).toBe(340);
  });

  it("keeps widths, flags and the size over a restart, with defaults for nothing or something broken", () => {
    const store = memory();
    expect(readNumber("documents.list", 360, store)).toBe(360);
    write("documents.list", 420, store);
    expect(readNumber("documents.list", 360, store)).toBe(420);
    store.setItem("finanzarchiv.layout.broken", "abc");
    expect(readNumber("broken", 7, store)).toBe(7);
    write("rail", true, store);
    expect(readFlag("rail", false, store)).toBe(true);
    write("rail", null, store);
    expect(readFlag("rail", false, store)).toBe(false);
    expect(readSize(store)).toBe("mittel");
    write("size", "gross", store);
    expect(readSize(store)).toBe("gross");
  });

  it("steps the size with Strg and +, − and 0", () => {
    expect(sizeStep("mittel", "+")).toBe("gross");
    expect(sizeStep("gross", "+")).toBe("gross");
    expect(sizeStep("klein", "-")).toBe("klein");
    expect(sizeStep("klein", "0")).toBe("mittel");
  });
});
