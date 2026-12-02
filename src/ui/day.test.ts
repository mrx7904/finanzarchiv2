import { describe, expect, it } from "vitest";
import { localDay } from "./day";

describe("localDay (#130)", () => {
  it("writes the local day, also just after midnight", () => {
    expect(localDay(new Date(2026, 11, 2, 0, 30))).toBe("2026-12-02");
    expect(localDay(new Date(2026, 0, 1, 0, 5))).toBe("2026-01-01");
    expect(localDay(new Date(2026, 1, 28, 23, 59))).toBe("2026-02-28");
  });
});
