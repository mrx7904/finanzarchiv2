import { describe, expect, it } from "vitest";
import { appendMonths } from "./loaded";

describe("months loaded while scrolling (#87)", () => {
  const loaded = (months: string[], days: string[], newer: string | null) => ({ months: months.map((month) => ({ month })), days: days.map((day) => ({ day })), newer, older: null, total: 0, monthsWithHits: 0 });

  it("joins the older months after those that stand and keeps the newer of the first answer", () => {
    const joined = appendMonths(loaded(["2026-03", "2026-02"], ["2026-03-01"], "2026-04"), loaded(["2026-01"], ["2026-01-05"], null));
    expect(joined.months.map((one) => one.month)).toEqual(["2026-03", "2026-02", "2026-01"]);
    expect(joined.days.map((one) => one.day)).toEqual(["2026-01-05", "2026-03-01"]);
    expect(joined.newer).toBe("2026-04");
  });

  it("never shows a month twice when two answers start from the same month", () => {
    const once = appendMonths(loaded(["2026-03", "2026-02"], [], null), loaded(["2026-01", "2025-12"], ["2026-01-05"], null));
    const twice = appendMonths(once, loaded(["2026-01", "2025-12"], ["2026-01-05"], null));
    expect(twice.months.map((one) => one.month)).toEqual(["2026-03", "2026-02", "2026-01", "2025-12"]);
    expect(twice.days.map((one) => one.day)).toEqual(["2026-01-05"]);
  });
});
