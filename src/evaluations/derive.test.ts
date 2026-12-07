import { describe, expect, it } from "vitest";
import { salaryMonthLabel } from "./derive";

describe("the page Gehalt", () => {
  it("names a month", () => {
    expect(salaryMonthLabel("2026-03")).toBe("März 2026");
  });
});
