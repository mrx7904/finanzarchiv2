import { describe, expect, it } from "vitest";
import { STEPS, atLeast, stepOf } from "./step";

describe("the step of a view (#84)", () => {
  it("follows the room at and beside every threshold", () => {
    expect(stepOf(1_100, 780)).toBe("S");
    expect(stepOf(STEPS.m - 1, 1_400)).toBe("S");
    expect(stepOf(STEPS.m, 1_400)).toBe("M");
    expect(stepOf(STEPS.l - 1, 2_000)).toBe("M");
    expect(stepOf(STEPS.l, STEPS.lHeight)).toBe("L");
    expect(stepOf(STEPS.xl - 1, 2_100)).toBe("L");
    expect(stepOf(STEPS.xl, 1_400)).toBe("XL");
  });

  it("gives M to a wide but low view, such as 3440 × 1440", () => {
    expect(stepOf(3_440 - 240, 1_440 - 52)).toBe("M");
    expect(stepOf(STEPS.l, STEPS.lHeight - 1)).toBe("M");
  });

  it("takes the step of each reference size of the drafts, the sidebar of 240 px subtracted", () => {
    expect(stepOf(1_280 - 240, 832 - 52)).toBe("S");
    expect(stepOf(2_560 - 240, 1_440 - 52)).toBe("M");
    expect(stepOf(3_840 - 240, 2_160 - 52)).toBe("L");
    expect(stepOf(5_120 - 240, 1_440 - 52)).toBe("XL");
  });

  it("orders the steps", () => {
    expect(atLeast("L", "M")).toBe(true);
    expect(atLeast("S", "M")).toBe(false);
    expect(atLeast("XL", "XL")).toBe(true);
  });
});
