import { describe, expect, it } from "vitest";
import { bandPath, foldDay, moreDocuments, placeRows, reach, stepPath, windowWords } from "./line";
import { timelineLeast } from "./Timeline";

describe("the reach of the line of time (#89)", () => {
  it("gives the days of the drafts at their widths, today at a third", () => {
    expect(reach(624, false)).toMatchObject({ back: 7, ahead: 16 });
    expect(reach(1748, true)).toMatchObject({ back: 15, ahead: 30 });
    expect(reach(2926, true)).toMatchObject({ back: 25, ahead: 51 });
    expect(reach(4256, true)).toMatchObject({ back: 37, ahead: 74 });
  });

  it("keeps a day at least 26 px wide at S and 38 px from M on", () => {
    for (const width of [500, 640, 900, 1200]) expect(reach(width, false).day).toBeGreaterThanOrEqual(26);
    for (const width of [1400, 1800, 3000, 4500]) expect(reach(width, true).day).toBeGreaterThanOrEqual(38);
  });

  it("reaches the next salary, the days back giving way", () => {
    expect(reach(624, false, 20)).toMatchObject({ back: 3, ahead: 20 });
    expect(reach(624, false, 40)).toMatchObject({ back: 1, ahead: 22 });
    expect(reach(624, false, 5)).toMatchObject({ back: 7, ahead: 16 });
  });
});

describe("the rows of a lane", () => {
  it("never lets two of 40 entries on 10 days lie over each other", () => {
    let seed = 89;
    const next = () => {
      seed = (seed * 1103515245 + 12345) % 2147483648;
      return seed;
    };
    const entries = Array.from({ length: 40 }, () => ({ day: next() % 10, span: 1 + (next() % 3) }));
    const rows = placeRows(entries, 4);
    for (let a = 0; a < entries.length; a += 1) {
      for (let b = a + 1; b < entries.length; b += 1) {
        const ea = entries[a];
        const eb = entries[b];
        if (!ea || !eb || rows[a] === null || rows[a] !== rows[b]) continue;
        const apart = ea.day + ea.span <= eb.day || eb.day + eb.span <= ea.day;
        expect(apart, `${a} and ${b} in row ${rows[a]}`).toBe(true);
      }
    }
    // What finds no row becomes a mark, and some do with 40 entries in 4 rows.
    expect(rows.filter((row) => row === null).length).toBeGreaterThan(0);
  });

  it("puts an entry in the first free row", () => {
    expect(placeRows([{ day: 0, span: 2 }, { day: 1, span: 1 }, { day: 2, span: 1 }], 2)).toEqual([0, 1, 0]);
  });
});

describe("a crowded day (#95)", () => {
  it("shows the first five documents and counts the rest", () => {
    const day = Array.from({ length: 61 }, (_, at) => at);
    expect(foldDay(day, 5)).toEqual({ shown: [0, 1, 2, 3, 4], more: 56 });
    expect(foldDay(day.slice(0, 5), 5)).toEqual({ shown: [0, 1, 2, 3, 4], more: 0 });
    expect(foldDay([], 5)).toEqual({ shown: [], more: 0 });
  });

  it("names one document and many", () => {
    expect(moreDocuments(1)).toBe("und 1 weiteres Dokument");
    expect(moreDocuments(56)).toBe("und 56 weitere Dokumente");
  });

  it("keeps for the line the least height its chart and lanes need at each step", () => {
    expect(timelineLeast("S")).toBe(144);
    expect(timelineLeast("M")).toBe(354);
    expect(timelineLeast("L")).toBe(518);
    expect(timelineLeast("XL")).toBe(518);
  });
});

describe("what is expected in a window (#172)", () => {
  it("names one day, the days of a month and days over two months", () => {
    expect(windowWords("2026-11-21", "2026-11-21")).toBe("21.11.");
    expect(windowWords("2026-11-08", "2026-11-12")).toBe("08. bis 12.11.");
    expect(windowWords("2026-11-28", "2026-12-02")).toBe("28.11. bis 02.12.");
  });

  it("draws a line of steps and leaves out a day without a height", () => {
    expect(stepPath([10, null, 30], 0, 2)).toBe("M0,10 L1,10 L2,30 L3,30");
    expect(stepPath([10, 20, 30], 1, 1)).toBe("M1,20 L2,20");
    expect(stepPath([null, null], 0, 1)).toBe("");
  });

  it("closes the band along the upper line and back along the lower", () => {
    expect(bandPath([null, 10, 20], [null, 30, 50])).toBe("M1,10 L2,10 L2,20 L3,20 L3,50 L2,50 L2,30 L1,30 Z");
    expect(bandPath([null], [null])).toBe("");
  });
});
