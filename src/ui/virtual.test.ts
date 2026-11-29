// #60: a long list draws only what is in view and a few rows around it.
import { describe, expect, it } from "vitest";
import { windowOf } from "./virtual";

describe("the window of a long list (#60)", () => {
  it("draws the rows in view and twelve around them, the rest as room", () => {
    const at = windowOf(57 * 1000, 900, 57, 5000);
    expect(at.start).toBe(988);
    expect(at.end).toBe(1000 + Math.ceil(900 / 57) + 12);
    expect(at.above).toBe(988 * 57);
    expect(at.above + (at.end - at.start) * 57 + at.below).toBe(5000 * 57);
  });

  it("starts at the top and ends at the last row", () => {
    expect(windowOf(0, 900, 57, 5000).start).toBe(0);
    const last = windowOf(57 * 5000, 900, 57, 5000);
    expect(last.end).toBe(5000);
    expect(last.below).toBe(0);
  });

  it("draws a first few rows before their height is known", () => {
    expect(windowOf(0, 900, 0, 5000)).toEqual({ start: 0, end: 40, above: 0, below: 0 });
    expect(windowOf(0, 900, 57, 0)).toEqual({ start: 0, end: 0, above: 0, below: 0 });
  });
});
