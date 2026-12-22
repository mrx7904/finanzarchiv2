import { describe, expect, it } from "vitest";
import type { AheadRow, ExpectedDayRow, ExpectedPaymentRow } from "../bindings";
import { aboutEuros, availableTitle, corners, course, dayOfWeek, dueSentence, mondays, partsOf, placeTags, placeValues, placesOf, spanSentence, tagOf, windowWords } from "./course";

const payment = (over: Partial<ExpectedPaymentRow> = {}): ExpectedPaymentRow => ({ name: "Beispiel Musik", cents: -1_199, text: "-11,99 €", incoming: false, moved: false, earliest: "2026-11-21", latest: "2026-11-21", exact: true, about: false, ...over });
const day = (iso: string, balance: number, payments: ExpectedPaymentRow[] = [], spread = 0): ExpectedDayRow => ({ day: iso, payments, balance, low: balance - spread, high: balance + spread });
const ahead = (over: Partial<AheadRow> = {}): AheadRow => ({ today: "2026-10-31", balance: 241_230, known: "2026-10-28", salaries: ["2026-11-28"], out: 209_100, lowest: day("2026-11-27", 32_130, [], 25_000), due: [], days: [], awaited: [], ...over });

describe("the course of the money that is left", () => {
  const y = (cents: number) => 100 - cents / 100;

  it("runs down to a payment and steps down at it", () => {
    const days = [day("2026-10-31", 100_00), day("2026-11-01", 80_00, [payment({ cents: -10_00 })])];
    expect(corners(days, [0, 10], [])).toEqual([{ x: 0, cents: 100_00, rises: false }, { x: 10, cents: 90_00, rises: false }, { x: 10, cents: 80_00, rises: false }]);
  });

  it("rises at a salary, in its own tone, and runs on after it", () => {
    const salary = payment({ name: "Beispiel Software GmbH", cents: 50_00, incoming: true });
    const days = [day("2026-11-27", 20_00), day("2026-11-28", 70_00, [salary]), day("2026-11-29", 60_00)];
    const drawn = course(corners(days, [0, 10, 20], ["2026-11-28"]), y);
    expect(drawn.lines).toEqual([{ tone: "left", path: "M0,80 L10,80" }, { tone: "salary", path: "M10,80 L10,30" }, { tone: "left", path: "M10,30 L20,40" }]);
    expect(corners(days, [0, 10, 20], []).some((one) => one.rises)).toBe(false);
  });

  it("is short from exactly where it passes zero", () => {
    const points = corners([day("2026-10-31", 10_00), day("2026-11-01", -10_00)], [0, 10], []);
    expect(points[1]).toEqual({ x: 5, cents: 0, rises: false });
    expect(course(points, y)).toEqual({
      lines: [{ tone: "left", path: "M0,90 L5,100" }, { tone: "short", path: "M5,100 L10,110" }],
      left: "M0,100 L0,90 L5,100 L10,100 L10,100 Z",
      missing: "M0,100 L0,100 L5,100 L10,110 L10,100 Z",
    });
  });

  it("has no area of what is missing where it lasts, and nothing for no day", () => {
    expect(course(corners([day("2026-10-31", 10_00), day("2026-11-01", 5_00)], [0, 10], []), y).missing).toBe("");
    expect(course([], y)).toEqual({ lines: [], left: "", missing: "" });
  });

  it("spreads its days over the plot and names its Mondays away from the ends", () => {
    expect(placesOf(3, 60, 160)).toEqual([60, 110, 160]);
    expect(placesOf(1, 60, 160)).toEqual([60]);
    const days = Array.from({ length: 17 }, (_, at) => day(new Date(Date.UTC(2026, 9, 31 + at)).toISOString().slice(0, 10), 0));
    expect(mondays(days, placesOf(17, 0, 160), 30)).toEqual([{ day: "2026-11-09", x: 90 }]);
    expect(dayOfWeek("2026-11-09")).toBe("Mo 09.11.");
  });
});

describe("what a day's balance is made of", () => {
  it("adds up to the balance to the cent, what was due before today included", () => {
    const salary = payment({ cents: 100_00, incoming: true });
    const days = [day("2026-10-31", 180_00), day("2026-11-01", 140_00, [payment({ cents: -30_00 })]), day("2026-11-02", 235_50, [salary])];
    const way = ahead({ balance: 200_00, due: [day("2026-10-30", 0, [payment({ cents: -15_00 })])], days });
    expect(partsOf(way, 0)).toEqual({ incoming: 0, paid: 15_00, payments: 1, everyday: 5_00 });
    expect(partsOf(way, 1)).toEqual({ incoming: 0, paid: 45_00, payments: 2, everyday: 15_00 });
    const last = partsOf(way, 2);
    expect(last).toEqual({ incoming: 100_00, paid: 45_00, payments: 2, everyday: 19_50 });
    expect(way.balance + last.incoming - last.paid - last.everyday).toBe(235_50);
  });
});

describe("the amounts on the course", () => {
  const room = { width: 50, height: 16, left: 60, right: 400 };

  it("stand above it where it falls away, and below it where money is missing", () => {
    const line = [{ x: 60, y: 50 }, { x: 400, y: 60 }];
    expect(placeValues([{ x: 100, y: 51, below: false }], line, room)).toEqual([{ left: 105, top: 30 }]);
    expect(placeValues([{ x: 100, y: 51, below: true }], line, room)).toEqual([{ left: 105, top: 56 }]);
  });

  it("stand left of their point before a salary and at the end, never on the axis", () => {
    const line = [{ x: 60, y: 80 }, { x: 200, y: 80 }, { x: 200, y: 10 }, { x: 400, y: 10 }];
    expect(placeValues([{ x: 190, y: 80, below: false }], line, room)).toEqual([{ left: 145, top: 59 }]);
    expect(placeValues([{ x: 70, y: 80, below: false }], [{ x: 60, y: 80 }, { x: 80, y: 80 }, { x: 80, y: 10 }], room)).toEqual([null]);
  });

  it("give way to those named before them", () => {
    const line = [{ x: 60, y: 80 }, { x: 400, y: 80 }];
    const placed = placeValues(Array.from({ length: 8 }, () => ({ x: 200, y: 80, below: false })), line, room);
    expect(placed[0]).toEqual({ left: 205, top: 59 });
    expect(placed.at(-1)).toBeNull();
  });
});

describe("the tags under the course", () => {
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

  it("say how sure it is and what is already taken off", () => {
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
