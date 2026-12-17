import { describe, expect, it, vi } from "vitest";
import { NOTHING_CHANGED } from "../bindings";
import { periodChoices, periodLabel, periodRange, amountText, bankLine, bookingFilter, bookingWho, cardLine, formatIsoDay, monthCount, monthsLine, moneyPath, partyYearLine, severalAnswer } from "./describe";

describe("Konten and Umsätze", () => {
  it("says the bank's last balance with its day", () => {
    expect(formatIsoDay("2026-11-26")).toBe("26.11.2026");
    expect(bankLine("1.234,56 €", "2026-10-31")).toBe("Laut Bank am 31.10.2026: 1.234,56 €");
    expect(bankLine(null, null)).toBe("Noch kein Kontoauszug gelesen");
  });

  it("names a booking by its party, else the bank's other side, else its kind", () => {
    expect(bookingWho("Testhaus Energie", "TESTHAUS ENERGIE AG", "Lastschrift")).toBe("Testhaus Energie");
    expect(bookingWho(null, "TESTHAUS ENERGIE AG", "Lastschrift")).toBe("TESTHAUS ENERGIE AG");
    expect(bookingWho(null, null, "Abschluss")).toBe("Abschluss");
  });

  it("leaves empty fields out of the filter", () => {
    expect(bookingFilter(3, "", "2026-02-28", "", "  ", 200)).toEqual({ account: 3, from: null, to: "2026-02-28", category: null, withoutCategory: null, direction: null, document: null, text: null, offset: 200, limit: 200 });
    expect(bookingFilter(null, "", "", "none", "", 0, 200, "out")).toMatchObject({ category: null, withoutCategory: true, direction: "out" });
    expect(bookingFilter(null, "", "", "", "", 0, 200, "", "without")).toMatchObject({ document: "without" });
    expect(bookingFilter(null, "2026-01-01", "", "7", "Miete", 0)).toMatchObject({ account: null, from: "2026-01-01", category: 7, text: "Miete" });
  });

  it("builds the path Konten › Konto › Umsätze with each earlier segment a way back", () => {
    const back = { toAccounts: vi.fn() };
    expect(moneyPath(null, false, back)).toEqual([{ label: "Konten", onSelect: undefined }]);
    const path = moneyPath("Beispielbank …3000", true, back);
    expect(path.map((segment) => segment.label)).toEqual(["Konten", "Beispielbank …3000", "Umsätze"]);
    path[0]?.onSelect?.();
    expect(back.toAccounts).toHaveBeenCalledOnce();
    expect(moneyPath(null, true, back).map((segment) => segment.label)).toEqual(["Konten", "Alle Umsätze"]);
  });
});

describe("an opened booking", () => {
  it("names the party over the year and what a card holds", () => {
    expect(partyYearLine({ party: "Testhaus Energie", year: 2026, count: 4, sum: "254,00 €", incoming: false })).toBe(
      "Testhaus Energie in 2026: 4 Umsätze, zusammen 254,00 € aus",
    );
    expect(partyYearLine({ party: "Beispiel GmbH", year: 2026, count: 1, sum: "3.000,00 €", incoming: true })).toBe(
      "Beispiel GmbH in 2026: 1 Umsatz, zusammen 3.000,00 € ein",
    );
    expect(cardLine("Rechnung", "R-7", "2026-02-01", "85,00 €")).toBe("Rechnung · Nr. R-7 · 01.02.2026 · 85,00 €");
    expect(cardLine("Zahlungsbeleg", null, undefined, "12,00 €")).toBe("Zahlungsbeleg · 12,00 €");
  });
});

describe("Konten and Umsätze as designed", () => {
  it("reads and writes amounts in whole cents, money in with a +", () => {
    expect(amountText(259440)).toBe("+2.594,40 €");
    expect(amountText(-7800, false)).toBe("78,00 €");
    expect(amountText(7800, false)).toBe("78,00 €");
  });
  it("puts as many months side by side as stay at least 520 px wide, at most six", () => {
    // The room of the months at the reference sizes: the view less its padding, the detail and the gap to it.
    expect(monthCount(2328 - 48 - 340 - 16)).toBe(3);
    expect(monthCount(3608 - 48 - 1040 - 16)).toBe(4);
    expect(monthCount(4888 - 48 - 400 - 16)).toBe(6);
    expect(monthCount(1056)).toBe(2);
    expect(monthCount(1055)).toBe(1);
    expect(monthCount(9000)).toBe(6);
  });
});

describe("the filters of Umsätze", () => {
  it("offer every year, the months of the chosen one, and from and to", () => {
    expect(periodChoices([2026, 2025], "").map((one) => one.value)).toEqual(["", "2026", "2025", "range"]);
    const chosen = periodChoices([2026, 2025], "2025-03");
    expect(chosen.length).toBe(1 + 2 + 12 + 1);
    expect(chosen[3]).toEqual({ value: "2025-01", label: "Januar 2025" });
  });

  it("turn a period into its first and last day", () => {
    expect(periodRange("2026", "", "")).toEqual({ from: "2026-01-01", to: "2026-12-31" });
    expect(periodRange("2024-02", "", "")).toEqual({ from: "2024-02-01", to: "2024-02-29" });
    expect(periodRange("2026-11", "", "")).toEqual({ from: "2026-11-01", to: "2026-11-30" });
    expect(periodRange("range", "2026-03-05", "2026-04-01")).toEqual({ from: "2026-03-05", to: "2026-04-01" });
    expect(periodRange("", "", "")).toEqual({ from: "", to: "" });
    expect(periodLabel("2026-03", "", "")).toBe("März 2026");
    expect(periodLabel("range", "2026-03-05", "")).toBe("05.03.2026 bis …");
  });

  it("count how many show of how many were found", () => {
    expect(monthsLine(2331, 13)).toBe("2.331 Buchungen in 13 Monaten");
    expect(monthsLine(1, 1)).toBe("1 Buchung in 1 Monat");
  });
});

describe("a category chosen for several bookings", () => {
  it("names the refusals, and says quietly when every booking had the category already", () => {
    expect(severalAnswer(2, 1, 5)).toBe("2 von 5 Buchungen blieben, wie sie waren");
    expect(severalAnswer(0, 3, 5)).toBeNull();
    expect(severalAnswer(0, 5, 5)).toBe(NOTHING_CHANGED);
  });
});
