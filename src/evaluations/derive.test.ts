import { describe, expect, it } from "vitest";
import { salaryMonthLabel } from "./derive";

describe("the page Gehalt (#65)", () => {
  it("names a month", () => {
    expect(salaryMonthLabel("2026-03")).toBe("März 2026");
  });
});
