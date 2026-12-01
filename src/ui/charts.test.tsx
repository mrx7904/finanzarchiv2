// The chart pieces of #84: where their marks stand, what they say to a screen reader, and how the keyboard reaches them.
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { euros, wholeEuros } from "./amount";
import { axisTicks, bridge, columnsSentence, coursePath, gridSentence, heatLevel, heatText, labelEvery, rampColor, share, stack } from "./chartGeometry";
import { AreaLine, Bridge, CategoryGrid, ChangeMark, Course, DayStrip, FigureBand, MonthDots, PairedBars, StackedBars } from "./Charts";

describe("the axis", () => {
  it("lays round lines over every value, zero among them", () => {
    expect(axisTicks([230_000, 180_000])).toEqual({ ticks: [0, 100_000, 200_000, 300_000], low: 0, high: 300_000 });
    expect(axisTicks([1_231_300], 3).ticks).toEqual([0, 500_000, 1_000_000, 1_500_000]);
    expect(axisTicks([-42_000, 61_000]).ticks).toEqual([-50_000, 0, 50_000, 100_000]);
  });

  it("never steps below a euro and has two lines for nothing at all", () => {
    expect(axisTicks([120]).ticks).toEqual([0, 100, 200]);
    expect(axisTicks([]).ticks).toEqual([0, 100]);
  });

  it("places a value between its ends", () => {
    expect(share(150, { low: 0, high: 300 })).toBe(0.5);
    expect(share(0, { low: -100, high: 300 })).toBe(0.25);
    expect(share(5, { low: 5, high: 5 })).toBe(0);
  });
});

describe("the marks", () => {
  it("stacks the parts from the bottom and leaves out a category without money", () => {
    expect(stack([100, 0, 50], { low: 0, high: 200 })).toEqual([
      { index: 0, bottom: 0, height: 0.5 },
      { index: 2, bottom: 0.5, height: 0.25 },
    ]);
  });

  it("lets each step of a bridge float from where the one before ended", () => {
    expect(bridge(1_000, [500, -200, -100], 1_200)).toEqual([
      { from: 0, to: 1_000 },
      { from: 1_000, to: 1_500 },
      { from: 1_500, to: 1_300 },
      { from: 1_300, to: 1_200 },
      { from: 0, to: 1_200 },
    ]);
  });

  it("gives the largest cell of the grid the strongest gray and nothing no gray", () => {
    expect(heatLevel(600, 600)).toBe(1);
    expect(heatLevel(301, 600)).toBe(3);
    expect(heatLevel(1, 600)).toBe(6);
    expect(heatLevel(0, 600)).toBeNull();
    expect(heatLevel(null, 600)).toBeNull();
    expect([1, 2, 3].map(heatText)).toEqual(["var(--surface)", "var(--surface)", "var(--surface)"]);
    expect([4, 5, 6].map(heatText)).toEqual(["var(--fg)", "var(--fg)", "var(--fg)"]);
  });

  it("takes the ramp in its order and the last gray for every further category", () => {
    expect([0, 5, 6, 12].map(rampColor)).toEqual(["var(--cat-1)", "var(--cat-6)", "var(--cat-6)", "var(--cat-6)"]);
  });

  it("thins the labels so no more than the most stand", () => {
    expect(labelEvery(12)).toBe(1);
    expect(labelEvery(53)).toBe(5);
    expect(labelEvery(365, 8)).toBe(46);
  });

  it("draws a course from the left to the right edge, higher values higher", () => {
    const { line, area } = coursePath([0, 50, 100], 100, 10);
    expect(line).toBe("M0,10 L50,5 L100,0");
    expect(area).toBe("M0,10 L50,5 L100,0 L100,10 L0,10 Z");
    expect(coursePath([7, 7], 100, 10).line).toBe("M0,5 L100,5");
  });
});

describe("the amounts", () => {
  it("writes whole cents as the window does", () => {
    expect(euros(123_456)).toBe("1.234,56 €");
    expect(euros(5, true)).toBe("+0,05 €");
    expect(euros(-100)).toBe("-1,00 €");
    expect(wholeEuros(300_000)).toBe("3.000 €");
    expect(wholeEuros(-42_049)).toBe("-420 €");
  });
});

const months = ["Januar", "Februar", "März"];

describe("the sentence of each piece", () => {
  it("names the span, the highest and the lowest column", () => {
    expect(columnsSentence("Ausgaben je Monat", [{ label: "Januar", cents: 100_00 }, { label: "Februar", cents: 300_00 }, { label: "März", cents: 50_00 }])).toBe(
      "Ausgaben je Monat, Januar bis März: am höchsten Februar mit 300,00 €, am niedrigsten März mit 50,00 €.",
    );
    expect(columnsSentence("Leer", [])).toBe("Leer: keine Werte.");
  });

  it("names the largest cell of the grid", () => {
    expect(gridSentence("Kategorie mal Monat", [{ name: "Wohnen", values: [780_00, null, 780_00] }, { name: "Freizeit", values: [12_00, 910_00, null] }], months)).toBe(
      "Kategorie mal Monat, 2 Kategorien über 3 Spalten: am meisten Freizeit im Februar mit 910 €.",
    );
  });

  it("stands on the figure of every piece, with its figures", () => {
    const pieces = [
      renderToStaticMarkup(<StackedBars title="Ausgaben je Monat" categories={["Wohnen", "Lebensmittel"]} columns={[{ label: "Januar", parts: [780_00, 341_22], income: 2_594_40 }, { label: "Februar", parts: [780_00, 120_00] }]} />),
      renderToStaticMarkup(<PairedBars title="Ausgaben je Kategorie" names={["2026", "2025"]} columns={[{ label: "Wohnen", a: 7_800_00, b: 7_500_00 }]} />),
      renderToStaticMarkup(<AreaLine title="Kontostand" points={[{ label: "Januar", cents: 4_123_00 }, { label: "Oktober", cents: 12_313_00 }]} />),
      renderToStaticMarkup(<CategoryGrid title="Kategorie mal Monat" columns={months} rows={[{ name: "Wohnen", values: [780_00, 780_00, 780_00] }]} />),
      renderToStaticMarkup(<Bridge title="Vom Kontostand zum Kontostand" start={{ label: "Januar", cents: 4_123_00 }} steps={[{ name: "Einnahmen", cents: 26_138_60 }, { name: "Wohnen", cents: -7_800_00 }]} end={{ label: "Oktober", cents: 22_461_60 }} />),
      renderToStaticMarkup(<MonthDots title="Musik" months={[{ label: "Januar", state: "paid", cents: 11_99 }, { label: "Februar", state: "changed", cents: 12_99 }, { label: "März", state: "open" }]} />),
      renderToStaticMarkup(<DayStrip title="Oktober" days={[{ label: "1.", out: 34_12, income: 0 }, { label: "2.", out: 0, income: 2_594_40 }]} />),
    ];
    for (const piece of pieces) expect(piece).toMatch(/^<figure data-chart="[a-z]+" aria-label="[^"]+\d[^"]*\."/);
    expect(pieces[1]).toContain("2026 zusammen 7.800,00 €, 2025 zusammen 7.500,00 €");
    expect(pieces[2]).toContain("von 4.123,00 € (Januar) auf 12.313,00 € (Oktober)");
    expect(pieces[4]).toContain("Januar 4.123,00 €, Einnahmen +26.138,60 €, Wohnen -7.800,00 €, Oktober 22.461,60 €.");
    expect(pieces[5]).toContain("Musik, 3 Monate: 1 gebucht, 1 Betrag geändert, 1 noch offen.");
    expect(pieces[6]).toContain("Eingänge an 1 Tag.");
  });

  it("says the small course and the mark of a change in words", () => {
    expect(renderToStaticMarkup(<Course title="Ausgaben" values={[100_00, 300_00]} labels={["Januar", "Februar"]} />)).toContain('role="img" aria-label="Ausgaben: von 100,00 € (Januar) auf 300,00 € (Februar)');
    expect(renderToStaticMarkup(<Course title="Ausgaben" values={[1, 2]} hidden />)).toContain('aria-hidden="true"');
    expect(renderToStaticMarkup(<ChangeMark change={{ text: "+18 %", tone: "worse" }} />)).toContain('aria-label="+18 %, schlechter"');
  });
});

describe("the axis under every chart with an amount", () => {
  it("stands in each piece that draws amounts", () => {
    const withAxis = [
      <StackedBars key="s" title="A" categories={["W"]} columns={[{ label: "J", parts: [1_00] }]} />,
      <PairedBars key="p" title="A" names={["a", "b"]} columns={[{ label: "J", a: 1, b: 2 }]} />,
      <AreaLine key="l" title="A" points={[{ label: "J", cents: 1 }]} />,
      <CategoryGrid key="g" title="A" columns={["J"]} rows={[{ name: "W", values: [1_00] }]} />,
      <Bridge key="b" title="A" start={{ label: "J", cents: 1 }} steps={[]} end={{ label: "O", cents: 1 }} />,
      <DayStrip key="d" title="A" days={[{ label: "1.", out: 1, income: 0 }]} />,
    ];
    for (const piece of withAxis) expect(renderToStaticMarkup(piece)).toContain("data-axis");
  });
});

describe("the keyboard", () => {
  it("reaches the parts only where they lead somewhere, by one stop per chart", () => {
    const columns = [{ label: "Januar", parts: [1_00] }, { label: "Februar", parts: [2_00] }, { label: "März", parts: [3_00] }];
    const quiet = renderToStaticMarkup(<StackedBars title="A" categories={["W"]} columns={columns} />);
    expect(quiet).not.toContain("<button");
    const leading = renderToStaticMarkup(<StackedBars title="A" categories={["W"]} columns={columns} chosen={1} onChoose={() => undefined} />);
    expect(leading.match(/<button/g)).toHaveLength(3);
    expect(leading.match(/tabindex="0"/g)).toHaveLength(1);
    expect(leading).toMatch(/aria-label="Februar: 2,00 €, W 2,00 €" aria-pressed="true"[^>]*tabindex="0"/);
  });

  it("lets each part of a stack lead to its own bookings, one stop for the chart", () => {
    const columns = [{ label: "Januar", parts: [1_00, 2_00] }, { label: "Februar", parts: [3_00, 0] }];
    const html = renderToStaticMarkup(<StackedBars title="A" categories={["Wohnen", "Essen"]} columns={columns} onChoosePart={() => undefined} />);
    expect(html.match(/<button/g)).toHaveLength(3);
    expect(html.match(/tabindex="0"/g)).toHaveLength(1);
    expect(html).toContain('aria-label="Januar, Essen: 2,00 €"');
    expect(html).not.toMatch(/aria-hidden="true"[^>]*><span[^>]*><button/);
  });

  it("gives the band of key figures its course only from M on", () => {
    const figures = [{ label: "Ausgaben", value: "16.746,40 €", change: { text: "-3,1 %", tone: "better" as const }, course: [1, 2, 3] }];
    expect(renderToStaticMarkup(<FigureBand figures={figures} step="S" />)).not.toContain('data-chart="course"');
    expect(renderToStaticMarkup(<FigureBand figures={figures} step="M" />)).toContain('data-chart="course"');
  });
});
