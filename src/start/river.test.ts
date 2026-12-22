import { describe, expect, it } from "vitest";
import type { AheadRow, ExpectedDayRow, ExpectedPaymentRow } from "../bindings";
import { aboutEuros, availableTitle, dueSentence, outSentence, placeTags, placesOf, river, shortPath, spanSentence, stretches, tagOf, windowWords } from "./river";

const payment = (over: Partial<ExpectedPaymentRow> = {}): ExpectedPaymentRow => ({ name: "Beispiel Musik", cents: -1_199, text: "-11,99 €", incoming: false, moved: false, earliest: "2026-11-21", latest: "2026-11-21", exact: true, about: false, ...over });
const day = (iso: string, balance: number, payments: ExpectedPaymentRow[] = [], spread = 0): ExpectedDayRow => ({ day: iso, payments, balance, low: balance - spread, high: balance + spread });
const ahead = (over: Partial<AheadRow> = {}): AheadRow => ({ today: "2026-10-31", balance: 241_230, known: "2026-10-28", salaries: ["2026-11-28"], out: 209_100, lowest: day("2026-11-27", 32_130, [], 25_000), due: [], days: [], awaited: [], ...over });

describe("the river of the money that is left", () => {
  it("is as wide as what is left and bends only at a payment", () => {
    const days = [day("2026-10-31", 100_00), day("2026-11-01", 100_00), day("2026-11-02", 50_00, [payment()])];
    expect(river(days, [0, 10, 20], 100, 100_00).expected).toBe("M0,0 L10,0 C15,0 15,25 20,25 L20,75 C15,75 15,100 10,100 L0,100 Z");
  });

  it("is a thread where nothing is left, and nothing for a single day", () => {
    const days = [day("2026-10-31", -5_00), day("2026-11-01", -9_00)];
    expect(river(days, [0, 10], 100, 100_00).expected).toBe("M0,49.3 L10,49.3 L10,50.8 L0,50.8 Z");
    expect(river(days.slice(0, 1), [0], 100, 100_00)).toEqual({ expected: "", thrifty: "" });
  });

  it("opens at each salary and runs on after it", () => {
    const days = ["2026-11-26", "2026-11-27", "2026-11-28", "2026-11-29", "2026-11-30"].map((iso) => day(iso, 0));
    expect(stretches(days, ["2026-11-28"])).toEqual([{ from: 0, to: 1, opens: false }, { from: 1, to: 2, opens: true }, { from: 2, to: 4, opens: false }]);
    expect(stretches(days, ["2026-11-27", "2026-11-30"])).toEqual([{ from: 0, to: 1, opens: true }, { from: 1, to: 3, opens: false }, { from: 3, to: 4, opens: true }]);
    expect(stretches(days, [])).toEqual([{ from: 0, to: 4, opens: false }]);
  });

  it("is as wide as the figure above it says, not as a dear week would leave", () => {
    const days = [day("2026-10-31", 80_00, [], 20_00), day("2026-11-01", 80_00, [], 20_00)];
    expect(river(days, [0, 10], 100, 100_00)).toEqual({ expected: "M0,10 L10,10 L10,90 L0,90 Z", thrifty: "M0,0 L10,0 L10,100 L0,100 Z" });
  });

  it("is drawn short where less than nothing is left", () => {
    const days = [day("2026-10-31", 5), day("2026-11-01", -5), day("2026-11-02", -9), day("2026-11-03", 7)];
    expect(shortPath(days, [0, 10, 20, 30], 50)).toBe("M10,50 H20");
  });

  it("spreads its days over the width", () => {
    expect(placesOf(3, 100)).toEqual([0, 50, 100]);
    expect(placesOf(1, 100)).toEqual([0]);
  });
});

describe("the tags under the river", () => {
  const isFree = (entries: { x: number; weight: number }[], rows: number, tag: number, width: number) => {
    const placed = placeTags(entries, { rows, tag, width }).filter((one) => one.row !== null);
    for (const one of placed) {
      expect(one.left).toBeGreaterThanOrEqual(0);
      expect(one.left + tag).toBeLessThanOrEqual(width);
      for (const other of placed) {
        if (one === other) continue;
        const [a, b] = [one.row ?? 0, other.row ?? 0];
        if (a === b) expect(one.left + tag <= other.left || other.left + tag <= one.left).toBe(true);
        // The line of a lower tag never runs through one above it.
        if (a > b) expect(one.x > other.left && one.x < other.left + tag).toBe(false);
      }
    }
    return placed.length;
  };

  it("puts an earlier one below a later one, so its line runs down beside it", () => {
    expect(placeTags([{ x: 100, weight: 1 }, { x: 150, weight: 1 }, { x: 600, weight: 1 }], { rows: 3, tag: 100, width: 1_000 })).toMatchObject([{ row: 1 }, { row: 0 }, { row: 0 }]);
  });

  it("stands left of its line at the right edge", () => {
    expect(placeTags([{ x: 960, weight: 1 }], { rows: 3, tag: 100, width: 1_000 })).toEqual([{ x: 960, left: 860, row: 0 }]);
  });

  it("lets the lightest give way where more meet than there are rows", () => {
    const entries = [{ x: 100, weight: 780 }, { x: 110, weight: 12 }, { x: 120, weight: 90 }];
    expect(placeTags(entries, { rows: 2, tag: 100, width: 1_000 }).map((one) => one.row)).toEqual([1, null, 0]);
  });

  it("never lets two of many lie over each other", () => {
    let seed = 219;
    const next = (most: number) => {
      seed = (seed * 1_103_515_245 + 12_345) % 2_147_483_648;
      return seed % most;
    };
    for (let run = 0; run < 40; run += 1) {
      const width = 600 + next(1_400);
      const entries = Array.from({ length: 1 + next(25) }, () => ({ x: next(width), weight: next(1_000) })).sort((a, b) => a.x - b.x);
      expect(isFree(entries, 3, 188, width)).toBeGreaterThan(0);
    }
  });
});

describe("the words of what is available", () => {
  it("round an estimate to tens of euros, what is left never up", () => {
    expect(aboutEuros(32_990)).toBe("320 €");
    expect(aboutEuros(209_600, "near")).toBe("2.100 €");
    expect(aboutEuros(9_950)).toBe("99 €");
    expect(aboutEuros(-2_050)).toBe("-21 €");
    expect(aboutEuros(0)).toBe("0 €");
  });

  it("say until when, and when it does not last", () => {
    expect(availableTitle(ahead())).toBe("Verfügbar bis zum Gehalt am 28.11.");
    expect(availableTitle(ahead({ salaries: [] }))).toBe("Verfügbar in den nächsten 30 Tagen");
    expect(availableTitle(ahead({ lowest: day("2026-11-27", -1_00) }))).toBe("Es fehlen bis zum Gehalt am 28.11.");
  });

  it("say what lay on the accounts, what goes out and how sure that is", () => {
    expect(outSentence(ahead(), "2.412 €")).toBe("Am 28.10. waren es 2.412 €. Davon gehen bis dahin etwa 2.090 € raus.");
    expect(outSentence(ahead({ known: "2026-10-31", out: 0 }), "2.412 €")).toBe("Heute sind es 2.412 €, und bis dahin geht nichts mehr raus.");
    expect(spanSentence(ahead().lowest)).toBe("Je nach Ausgaben zwischen 71 € und 570 €.");
    expect(spanSentence(day("2026-11-27", 32_130))).toBeNull();
    expect(spanSentence(day("2026-11-27", -111_000, [], 30_000))).toBe("Je nach Ausgaben zwischen 810 € und 1.410 €.");
    expect(dueSentence(ahead())).toBeNull();
    expect(dueSentence(ahead({ due: [day("2026-10-30", 0, [payment()])] }))).toBe("Eine fällige Zahlung seit dem 28.10. ist schon eingerechnet.");
    expect(dueSentence(ahead({ due: [day("2026-10-30", 0, [payment(), payment()])] }))).toBe("2 fällige Zahlungen seit dem 28.10. sind schon eingerechnet.");
  });

  it("name one payment with its day or window, and several as one", () => {
    expect(tagOf([])).toBeNull();
    expect(tagOf([payment()])).toEqual({ name: "Beispiel Musik", amount: "-12 €", when: "21.11.", moved: false, incoming: false });
    expect(tagOf([payment({ name: "Tagesgeld", moved: true, cents: -20_000, about: true, latest: "2026-11-24" })])).toMatchObject({ name: "Umbuchung Tagesgeld", amount: "etwa -200 €", when: "21. bis 24.11.", moved: true });
    expect(tagOf([payment(), payment({ moved: true, cents: -10_000 })])).toEqual({ name: "2 Zahlungen", amount: "-112 €", when: "", moved: false, incoming: false });
    expect(windowWords("2026-11-28", "2026-12-02")).toBe("28.11. bis 02.12.");
  });
});
