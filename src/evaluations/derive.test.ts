import { describe, expect, it } from "vitest";
import { lastMonth, periodWords, salaryMonthLabel } from "./derive";

const sums = (cents: number[]) => Array.from({ length: 12 }, (_, at) => ({ cents: cents[at] ?? 0, count: cents[at] ? 1 : 0 }));

describe("the period of a year (#38), as Start names it", () => {
  it("ends at the last month with a booking", () => {
    expect(lastMonth(sums([100, 100, 100]), sums([50, 0, 70]))).toBe(2);
    expect(lastMonth(sums([]), sums([]))).toBe(-1);
  });

  it("names the period and a month of the salary", () => {
    expect(periodWords(9)).toBe("Januar bis Oktober");
    expect(periodWords(0)).toBe("Januar");
    expect(salaryMonthLabel("2026-03")).toBe("März 2026");
  });
});
