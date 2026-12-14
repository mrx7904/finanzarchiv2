import { describe, expect, it } from "vitest";
import { aloneSentence, assignmentAmounts, commuteLine, homeofficeLine, homeofficeWithMax, monthsAxis, profileTexts, ratesLine, readProfile, reckoningLine } from "./steuern";

const amount = (cents: number) => ({ cents, text: `${Math.floor(cents / 100).toLocaleString("de-DE")},${String(cents % 100).padStart(2, "0")} €` });

describe("Steuern in four steps", () => {
  it("writes the reckoning of every kind in one line", () => {
    const parts = (kind: string, gross: number, share: number, refunded = 0, labour: number | null = null) => ({ kind, gross: amount(gross), refunded: amount(refunded), labour: labour === null ? null : amount(labour), sharePercent: share });
    expect(reckoningLine(parts("amount", 22000, 20), true)).toBe("220,00 € × 20 % beruflich");
    expect(reckoningLine(parts("amount", 28900, 100), true)).toBe("289,00 € × 100 %");
    expect(reckoningLine(parts("amount", 144000, 100, 96000), true)).toBe("(1.440,00 € − 960,00 € erstattet) × 100 %");
    expect(reckoningLine(parts("labour", 52000, 100, 0, 31000), false)).toBe("nur der Lohnanteil: 310,00 € von 520,00 €");
    expect(reckoningLine(parts("labour", 52000, 50, 1000, 31000), false)).toBe("nur der Lohnanteil: 310,00 € von 520,00 €, (310,00 € − 10,00 € erstattet) × 50 % Anteil");
    expect(reckoningLine(parts("noLabour", 52000, 100), false)).toBe("Lohnanteil fehlt, von 520,00 € zählt nichts");
  });

  it("writes the two lump sums out with one rate, two rates, the cap and the employer's support", () => {
    const way = (km: number, firstKm: number, restKm: number, first: number, rest: number, full: number, cap: number | null, employer: number) => ({ km, days: 150, firstKm, firstRate: amount(first), restKm, restRate: amount(rest), full: amount(full), cap: cap === null ? null : amount(cap), employer: employer > 0 ? amount(employer) : null, result: amount(0), oneRate: restKm === 0 || first === rest, ratesAlike: first === rest });
    expect(commuteLine(way(18, 18, 0, 30, 38, 81000, null, 12000))).toBe("18 km × 150 Tage × 0,30 € = 810,00 € · weniger 120,00 € Zuschuss des Arbeitgebers");
    expect(commuteLine(way(30, 20, 10, 30, 38, 147000, null, 0))).toBe("(20 km × 0,30 € + 10 km × 0,38 €) × 150 Tage = 1.470,00 €");
    expect(commuteLine(way(30, 20, 10, 38, 38, 171000, null, 0))).toBe("30 km × 150 Tage × 0,38 € = 1.710,00 €");
    expect(commuteLine(way(80, 20, 60, 38, 38, 456000, 450000, 0))).toBe("80 km × 150 Tage × 0,38 € = 4.560,00 € · höchstens 4.500,00 € ohne eigenes Auto");
    expect(ratesLine(way(18, 18, 0, 30, 38, 0, null, 0), 2025)).toBe("Satz 2025: 0,30 € bis km 20, 0,38 € ab km 21");
    expect(ratesLine(way(18, 18, 0, 38, 38, 0, null, 0), 2026)).toBe("Satz 2026: 0,38 € ab dem ersten Kilometer");
    expect(homeofficeLine({ days: 60, perDay: amount(600), full: amount(36000), max: amount(126000), result: amount(36000), capped: false })).toBe("60 Tage zu Hause × 6,00 € = 360,00 €");
    expect(homeofficeLine({ days: 250, perDay: amount(600), full: amount(150000), max: amount(126000), result: amount(126000), capped: true })).toBe("250 Tage zu Hause × 6,00 € = 1.500,00 € · höchstens 1.260,00 € im Jahr");
  });

  it("names the highest Homeoffice-Pauschale of the year once in the profile, capped or not", () => {
    const capped = { days: 250, perDay: amount(600), full: amount(150000), max: amount(126000), result: amount(126000), capped: true };
    expect(homeofficeWithMax(capped)).toBe("250 Tage zu Hause × 6,00 € = 1.500,00 € · höchstens 1.260,00 € im Jahr");
    expect(homeofficeWithMax({ ...capped, days: 60, full: amount(36000), result: amount(36000), capped: false })).toBe("60 Tage zu Hause × 6,00 € = 360,00 € · höchstens 1.260,00 € im Jahr");
  });

  it("cuts a month far above the others at the axis and names it", () => {
    const october = [16090, 4990, 28900, 0, 7990, 0, 0, 0, 22000, 150800, 52000, 10000];
    expect(monthsAxis(october)).toEqual({ values: october.filter((cents) => cents !== 150800), cut: 9 });
    expect(monthsAxis([100, 150, 180]).cut).toBeNull();
  });

  it("says in one sentence where a section has a document in one year only", () => {
    expect(aloneSentence({ label: "Handwerkerleistung", has: 2025, lacks: 2026, last: "2025-11-08" }, true)).toBe("Für 2026 fehlt noch ein Beleg für Handwerkerleistung, 2025 kam der letzte im November.");
    expect(aloneSentence({ label: "Fachliteratur", has: 2026, lacks: 2025, last: "2026-02-11" }, true)).toBe("Für 2025 fehlt ein Beleg für Fachliteratur, 2026 kam der letzte im Februar.");
  });
});

describe("amounts typed in Steuern", () => {
  const base = { commuteKm: 0, commuteDays: 0, ownCar: true, employerCommuteCents: 0, homeofficeDays: 0 };
  it("reads the profile once, with a German amount, and refuses what is no number", () => {
    expect(readProfile({ commuteKm: "18", commuteDays: "200", homeofficeDays: "20", employerCommuteCents: "12,50" }, base)).toEqual({
      profile: { ...base, commuteKm: 18, commuteDays: 200, homeofficeDays: 20, employerCommuteCents: 1_250 },
    });
    expect(readProfile({ commuteKm: "18,5", commuteDays: "0", homeofficeDays: "0", employerCommuteCents: "0" }, base)).toHaveProperty("error");
    expect(readProfile({ commuteKm: "18", commuteDays: "0", homeofficeDays: "0", employerCommuteCents: "-3" }, base)).toHaveProperty("error");
    expect(profileTexts({ ...base, employerCommuteCents: 1_250 }).employerCommuteCents).toBe("12,50");
  });
  it("reads refund and labour as German amounts", () => {
    expect(assignmentAmounts("1.234,56", "")).toEqual({ refundedCents: 123_456, labourCents: null });
    expect(assignmentAmounts("1.200", "450")).toEqual({ refundedCents: 120_000, labourCents: 45_000 });
    expect(assignmentAmounts("", "")).toEqual({ refundedCents: 0, labourCents: null });
    expect(assignmentAmounts("zwölf", "")).toHaveProperty("error");
  });
});
