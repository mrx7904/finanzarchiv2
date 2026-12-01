// The tip of a chart mark (#104): where it stands beside its mark inside the window, and what it says for each kind.
import { renderToStaticMarkup } from "react-dom/server";
import { createElement } from "react";
import { describe, expect, it } from "vitest";
import { Bridge, StackedBars } from "./Charts";
import { BESIDE, bridgeTip, cellTip, dayTip, monthTip, pairedTip, percentOf, placeTip, pointTip, stackColumnTip, stackPartTip, tipText, type Box } from "./tipLogic";

const view = { width: 1280, height: 832 };
const size = { width: 200, height: 80 };
const overlaps = (a: Box, b: Box) => a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom;
const boxOf = (place: { left: number; top: number }) => ({ left: place.left, top: place.top, right: place.left + size.width, bottom: place.top + size.height });
const inside = (box: Box) => box.left >= 8 && box.top >= 8 && box.right <= view.width - 8 && box.bottom <= view.height - 8;

describe("where a tip stands", () => {
  it("stands above its mark, centered on it", () => {
    const mark = { left: 600, top: 400, right: 620, bottom: 500 };
    expect(placeTip(mark, size, view)).toEqual({ side: "above", left: 510, top: 312 });
  });

  it("goes below a mark at the top of the window, beside one as high as the window", () => {
    expect(placeTip({ left: 600, top: 20, right: 620, bottom: 60 }, size, view).side).toBe("below");
    expect(placeTip({ left: 600, top: 10, right: 620, bottom: 820 }, size, view).side).toBe("right");
    expect(placeTip({ left: 1150, top: 10, right: 1170, bottom: 820 }, size, view).side).toBe("left");
  });

  it("stays inside the window at its edges and never covers its mark", () => {
    const marks: Box[] = [
      { left: 0, top: 300, right: 12, bottom: 420 },
      { left: 1270, top: 300, right: 1280, bottom: 420 },
      { left: 0, top: 0, right: 30, bottom: 30 },
      { left: 1250, top: 800, right: 1280, bottom: 832 },
      { left: 640, top: 0, right: 660, bottom: 832 },
    ];
    for (const mark of marks) {
      const box = boxOf(placeTip(mark, size, view));
      expect(inside(box)).toBe(true);
      expect(overlaps(box, mark)).toBe(false);
    }
  });

  it("sets a tip beside a column of bars, at the height of its part", () => {
    expect(placeTip({ left: 600, top: 300, right: 640, bottom: 340 }, size, view, BESIDE)).toEqual({ side: "right", left: 648, top: 280 });
    expect(placeTip({ left: 1200, top: 300, right: 1240, bottom: 340 }, size, view, BESIDE).side).toBe("left");
  });

  it("takes the roomiest side and stays inside when no side has the room", () => {
    for (const mark of [{ left: 100, top: 50, right: 1180, bottom: 780 }, { left: 0, top: 0, right: 1100, bottom: 832 }]) {
      expect(inside(boxOf(placeTip(mark, size, view)))).toBe(true);
    }
  });
});

describe("what a tip says", () => {
  it("names each part of a column, its total and its income", () => {
    const tip = stackColumnTip("Januar 2026", ["Wohnen", "Essen"], [780_00, 341_22], 1_121_22, 2_594_40);
    expect(tipText(tip)).toBe("Januar 2026, Wohnen 780,00 €, Essen 341,22 €, Zusammen 1.121,22 €, Einnahmen 2.594,40 €");
    expect(tip.rows.map((row) => row.swatch)).toEqual(["var(--cat-1)", "var(--cat-2)", undefined, "var(--ok)"]);
    // A column of one part is that part, without a total that says the same.
    expect(tipText(stackColumnTip("März", ["Betrag"], [12_00], 12_00, null))).toBe("März, Betrag 12,00 €");
  });

  it("gives a part of a stack its share of the column", () => {
    expect(tipText(stackPartTip("Januar 2026", "Essen", 1, 341_22, 1_121_22))).toBe("Januar 2026, Essen 341,22 €, Spalte zusammen 1.121,22 €, 30 % der Spalte");
    expect(percentOf(1, 1_000)).toBe("unter 1 %");
    expect(percentOf(0, 0)).toBe("");
  });

  it("counts where a chart counts", () => {
    const count = (value: number) => String(value / 100);
    expect(tipText(stackPartTip("Mär 26", "Rechnung", 0, 300, 400, count))).toBe("Mär 26, Rechnung 3, Spalte zusammen 4, 75 % der Spalte");
  });

  it("sets both series of a pair side by side with how far they lie apart", () => {
    expect(tipText(pairedTip("Wohnen", ["2026", "2025"], 7_800_00, 7_500_00))).toBe("Wohnen, 2026 7.800,00 €, 2025 7.500,00 €, 2026 +300,00 € (+4 %) zu 2025");
    expect(pairedTip("Mai", ["Brutto", "Netto"], 0, 0).note).toBe("Brutto gleich Netto");
    expect(pairedTip("Mai", ["2026", "2025"], 10_00, 0).note).toBe("2026 +10,00 € zu 2025");
  });

  it("gives a point of a line the change since the point before", () => {
    const points = [{ label: "05.01.2026", cents: 4_123_00 }, { label: "12.01.2026", cents: 3_900_50 }];
    expect(tipText(pointTip(points, 1) ?? { title: "", rows: [] })).toBe("12.01.2026, Stand 3.900,50 €, -222,50 € seit 05.01.2026");
    expect(pointTip(points, 0)?.note).toBeUndefined();
    expect(pointTip(points, 2)).toBeNull();
  });

  it("gives a cell of the grid the change since the month before", () => {
    const columns = ["Jan", "Feb", "Mär"];
    expect(tipText(cellTip("Freizeit", columns, [12_00, 910_00, null], 1))).toBe("Feb, Freizeit 910,00 €, +898,00 € zu Jan");
    expect(tipText(cellTip("Freizeit", columns, [12_00, 910_00, null], 2))).toBe("Mär, Freizeit nichts");
    expect(cellTip("Freizeit", columns, [null, 910_00, null], 1).note).toBeUndefined();
  });

  it("says where a step of the bridge leaves the balance", () => {
    expect(tipText(bridgeTip("Wohnen", -7_800_00, { from: 30_261_60, to: 22_461_60 }, true, "var(--cat-1)"))).toBe("Wohnen, Minus -7.800,00 €, Stand davor 30.261,60 €, Stand danach 22.461,60 €");
    expect(tipText(bridgeTip("Einnahmen", 26_138_60, { from: 4_123_00, to: 30_261_60 }, true, "var(--ok)"))).toBe("Einnahmen, Plus +26.138,60 €, Stand davor 4.123,00 €, Stand danach 30.261,60 €");
    expect(tipText(bridgeTip("31.12.2025", 4_123_00, { from: 0, to: 4_123_00 }, false, "var(--cat-4)"))).toBe("31.12.2025, Kontostand 4.123,00 €");
  });

  it("names a month of a recurring payment and a day of the strip", () => {
    expect(tipText(monthTip("Musik, Juli", "Betrag geändert", 12_99))).toBe("Musik, Juli, Betrag geändert 12,99 €");
    expect(tipText(monthTip("Musik, November", "noch offen", null))).toBe("Musik, November, noch offen");
    expect(tipText(dayTip("2. Oktober", 34_12, 2_594_40))).toBe("2. Oktober, Ausgaben 34,12 €, Eingänge +2.594,40 €");
    expect(dayTip("3. Oktober", 0, 0).rows).toHaveLength(1);
  });
});

describe("the marks that carry a tip", () => {
  it("gives every column and every part its key and no native title beside it", () => {
    const columns = [{ label: "Jan", full: "Januar 2026", parts: [1_00, 2_00] }, { label: "Feb", parts: [3_00, 0] }];
    const parts = renderToStaticMarkup(createElement(StackedBars, { title: "A", categories: ["Wohnen", "Essen"], columns, onChoosePart: () => undefined }));
    expect(parts.match(/data-tip="s:\d:\d"/g)).toHaveLength(3);
    expect(parts.match(/data-tip="c:\d"/g)).toHaveLength(2);
    const quiet = renderToStaticMarkup(createElement(StackedBars, { title: "A", categories: ["Wohnen"], columns }));
    expect(quiet.match(/data-tip="c:\d"/g)).toHaveLength(2);
    const bridge = renderToStaticMarkup(createElement(Bridge, { title: "A", start: { label: "J", cents: 1_00 }, steps: [{ name: "Einnahmen", cents: 2_00 }], end: { label: "O", cents: 3_00 }, onChoose: () => undefined }));
    expect(bridge.match(/data-tip="\d"/g)).toHaveLength(3);
    for (const html of [parts, quiet, bridge]) expect(html).not.toContain(" title=");
  });
});
