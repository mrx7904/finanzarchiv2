import { describe, expect, it } from "vitest";
import { keptMonths, lastMonths, monthCount, monthName, monthOptions, monthsOf, periodWords, wholeYear, withFrom, withTo, yearMonths } from "./period";

describe("the period of Auswertungen (#112)", () => {
  it("offers the months from January of the oldest year to the running month, newest first", () => {
    const options = monthOptions([2026, 2025], "2026-12-01");
    expect(options.length).toBe(24);
    expect(options[0]).toBe("2026-12");
    expect(options.at(-1)).toBe("2025-01");
    expect(monthOptions([2026, 2025], "2026-03-15")[0]).toBe("2026-03");
    // A newest year before the running one ends at its December.
    expect(monthOptions([2024], "2026-03-15")[0]).toBe("2024-12");
    expect(monthOptions([], "2026-03-15")).toEqual([]);
  });

  it("starts with the last twelve months and keeps a period that is still offered", () => {
    const options = monthOptions([2026, 2025], "2026-11-20");
    expect(lastMonths(options)).toEqual({ from: "2025-12", to: "2026-11" });
    expect(lastMonths(monthOptions([2026], "2026-03-02"))).toEqual({ from: "2026-01", to: "2026-03" });
    expect(keptMonths(options, "2025-03", "2025-08")).toEqual({ from: "2025-03", to: "2025-08" });
    // Not offered any more, broken or backwards: the last twelve months.
    expect(keptMonths(options, "2019-01", "2025-08")).toEqual({ from: "2025-12", to: "2026-11" });
    expect(keptMonths(options, "2026-05", "2026-02")).toEqual({ from: "2025-12", to: "2026-11" });
    expect(keptMonths(options, null, null)).toEqual({ from: "2025-12", to: "2026-11" });
    expect(lastMonths([])).toBeNull();
  });

  it("never runs backwards: the other month moves along", () => {
    expect(withFrom({ from: "2026-01", to: "2026-03" }, "2026-05")).toEqual({ from: "2026-05", to: "2026-05" });
    expect(withFrom({ from: "2026-01", to: "2026-03" }, "2025-11")).toEqual({ from: "2025-11", to: "2026-03" });
    expect(withTo({ from: "2026-04", to: "2026-06" }, "2026-02")).toEqual({ from: "2026-02", to: "2026-02" });
    expect(withTo({ from: "2026-04", to: "2026-06" }, "2026-09")).toEqual({ from: "2026-04", to: "2026-09" });
  });

  it("names the months of a period across a year's end with the year where one begins", () => {
    const months = monthsOf({ from: "2025-11", to: "2026-02" });
    expect(months.map((month) => month.short)).toEqual(["Nov 25", "Dez", "Jan 26", "Feb"]);
    expect(months.map((month) => month.full)).toEqual(["November 2025", "Dezember 2025", "Januar 2026", "Februar 2026"]);
    expect(months[3]).toMatchObject({ key: "2026-02", first: "2026-02-01", end: "2026-02-28" });
    expect(monthsOf({ from: "2028-02", to: "2028-02" })[0]?.end).toBe("2028-02-29");
    expect(monthsOf(yearMonths(2026)).map((month) => month.short)).toEqual(["Jan", "Feb", "Mär", "Apr", "Mai", "Jun", "Jul", "Aug", "Sep", "Okt", "Nov", "Dez"]);
    expect(monthCount({ from: "2024-12", to: "2026-01" })).toBe(14);
    expect(monthName("2026-03")).toBe("März 2026");
  });

  it("keeps the words of a year and says 'davor' for a period of months", () => {
    expect(wholeYear(yearMonths(2026))).toBe(2026);
    expect(wholeYear({ from: "2026-01", to: "2026-11" })).toBeNull();
    expect(periodWords(yearMonths(2026))).toEqual({ title: "2026", within: "in 2026", compared: "zu 2025", now: "2026", before: "2025", change: "zu 2025" });
    // Twelve months from January to December are the year, whichever way they were chosen.
    expect(periodWords({ from: "2025-01", to: "2025-12" }).compared).toBe("zu 2024");
    expect(periodWords({ from: "2025-12", to: "2026-11" })).toEqual({
      title: "Dezember 2025 bis November 2026",
      within: "von Dezember 2025 bis November 2026",
      compared: "zum Zeitraum davor",
      now: "Zeitraum",
      before: "Davor",
      change: "Änderung",
    });
    expect(periodWords({ from: "2026-03", to: "2026-03" })).toMatchObject({ title: "März 2026", within: "im März 2026" });
  });
});
