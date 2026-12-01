import { describe, expect, it } from "vitest";
import { monthsFor, tableRows } from "./konten";

describe("Konten in four steps (#91)", () => {
  it("gives each step its months, fewer where a field would be under 14 px", () => {
    expect(monthsFor("S", 600)).toBe(12);
    expect(monthsFor("M", 1200)).toBe(24);
    expect(monthsFor("L", 1800)).toBe(60);
    expect(monthsFor("XL", 1800)).toBe(60);
    expect(monthsFor("L", 700)).toBe(50);
    expect(monthsFor("S", 100)).toBe(7);
  });

  it("shares the height of the table among its rows between 30 and 90 px", () => {
    expect(tableRows(600, 3)).toEqual({ count: 3, height: 90 });
    expect(tableRows(600, 10)).toEqual({ count: 10, height: 60 });
    expect(tableRows(600, 40)).toEqual({ count: 20, height: 30 });
    expect(tableRows(600, 0)).toEqual({ count: 0, height: 30 });
  });
});
