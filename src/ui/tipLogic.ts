// What the tooltip of a chart mark says and where it stands (#104). Pure functions, tested in tipLogic.test.ts. A tip
// says what a mark is, its amount as the window writes it, and the one figure that helps the comparison its chart
// makes: the other series of a pair, the share of a part in its stack, the change since the point or the month
// before, where a step of the bridge starts and ends. Every figure is the chart's own, nothing is summed from the
// archive here (the stack's total is the height the chart already draws).
import { euros } from "./amount";
import { rampColor } from "./chartGeometry";

/** One line of a tip: a name, its value, the swatch of its mark where the chart draws one. */
export type TipRow = { label: string; value: string; swatch?: string; line?: boolean; strong?: boolean };
export type Tip = { title: string; rows: TipRow[]; note?: string };

/** A box on the screen, in CSS pixels of the window. */
export type Box = { left: number; top: number; right: number; bottom: number };
export type Side = "above" | "below" | "right" | "left";

/** The room between a tip and its mark, and between a tip and the edge of the window. */
export const TIP_GAP = 8;
export const TIP_MARGIN = 8;

/** A cell, a dot or a point: the tip above it, else below, else beside. */
export const ABOVE: Side[] = ["above", "below", "right", "left"];
/** A column of bars: the tip beside the whole column, so its stack and its height stay in sight. */
export const BESIDE: Side[] = ["right", "left", "above", "below"];

const clamp = (value: number, low: number, high: number) => Math.max(low, Math.min(value, Math.max(low, high)));

/**
 * Where a tip of `size` stands beside its mark inside a window of `view`: on the first side of `order` where it fits
 * whole, so it never covers the mark the pointer or the focus is on. Along the side it is centered on the mark and
 * held inside the window. When no side has the room (a mark as large as the window) it takes the roomiest side and
 * stays inside the window.
 */
export function placeTip(mark: Box, size: { width: number; height: number }, view: { width: number; height: number }, order: Side[] = ABOVE, gap = TIP_GAP, margin = TIP_MARGIN): { left: number; top: number; side: Side } {
  const centerX = (mark.left + mark.right) / 2;
  const centerY = (mark.top + mark.bottom) / 2;
  const across = clamp(centerX - size.width / 2, margin, view.width - margin - size.width);
  const along = clamp(centerY - size.height / 2, margin, view.height - margin - size.height);
  const sides: { side: Side; left: number; top: number; room: number; needs: number }[] = [
    { side: "above", left: across, top: mark.top - gap - size.height, room: mark.top - gap - margin, needs: size.height },
    { side: "below", left: across, top: mark.bottom + gap, room: view.height - margin - mark.bottom - gap, needs: size.height },
    { side: "right", left: mark.right + gap, top: along, room: view.width - margin - mark.right - gap, needs: size.width },
    { side: "left", left: mark.left - gap - size.width, top: along, room: mark.left - gap - margin, needs: size.width },
  ];
  sides.sort((a, b) => order.indexOf(a.side) - order.indexOf(b.side));
  const fits = sides.find((one) => one.room >= one.needs);
  const chosen = fits ?? sides.reduce((most, one) => (one.room / one.needs > most.room / most.needs ? one : most));
  return {
    side: chosen.side,
    left: clamp(chosen.left, margin, view.width - margin - size.width),
    top: clamp(chosen.top, margin, view.height - margin - size.height),
  };
}

/** The tip in one line, for a screen reader where the tip is the only place of its words. */
export function tipText(tip: Tip): string {
  const rows = tip.rows.map((row) => [row.label, row.value].filter(Boolean).join(" "));
  return [tip.title, ...rows, ...(tip.note ? [tip.note] : [])].join(", ");
}

/** A part of a whole in whole percent, a tiny part as "unter 1 %". */
export function percentOf(part: number, whole: number): string {
  if (whole === 0) return "";
  const fraction = part / whole;
  if (fraction > 0 && fraction < 0.005) return "unter 1 %";
  return `${Math.round(fraction * 100).toLocaleString("de-DE")} %`;
}

/** A change in percent with its sign, none against nothing. */
function changeOf(now: number, before: number): string {
  if (before === 0) return "";
  const percent = Math.round(((now - before) / Math.abs(before)) * 100);
  return `${percent > 0 ? "+" : ""}${percent.toLocaleString("de-DE")} %`;
}

type Format = (value: number) => string;

/** A whole column of a stack: each part with its swatch, the column's total, the income of the column. */
export function stackColumnTip(title: string, categories: string[], parts: number[], total: number, income: number | null | undefined, format: Format = euros): Tip {
  const rows: TipRow[] = parts.flatMap((cents, index) => (cents > 0 ? [{ label: categories[index] ?? "", value: format(cents), swatch: rampColor(index) }] : []));
  if (rows.length > 1 || rows.length === 0) rows.push({ label: "Zusammen", value: format(total), strong: true });
  else if (rows[0]) rows[0] = { ...rows[0], strong: true };
  if ((income ?? 0) > 0) rows.push({ label: "Einnahmen", value: format(income ?? 0), swatch: "var(--ok)", line: true });
  return { title, rows };
}

/** One part of a stack: its category and amount, the column it stands in, its share of that column. */
export function stackPartTip(title: string, category: string, index: number, cents: number, total: number, format: Format = euros): Tip {
  return {
    title,
    rows: [
      { label: category, value: format(cents), swatch: rampColor(index), strong: true },
      { label: "Spalte zusammen", value: format(total) },
    ],
    note: `${percentOf(cents, total)} der Spalte`,
  };
}

/** A pair of bars: both series with their swatches, and how far the first lies from the second. */
export function pairedTip(title: string, names: [string, string], a: number, b: number): Tip {
  const apart = a - b;
  const change = changeOf(a, b);
  return {
    title,
    rows: [
      { label: names[0], value: euros(a), swatch: rampColor(0), strong: true },
      { label: names[1], value: euros(b), swatch: rampColor(3) },
    ],
    note: apart === 0 ? `${names[0]} gleich ${names[1]}` : `${names[0]} ${euros(apart, true)}${change ? ` (${change})` : ""} zu ${names[1]}`,
  };
}

/** A point of a course: its value, and the change since the point before. */
export function pointTip(points: { label: string; cents: number }[], at: number, name = "Stand"): Tip | null {
  const point = points[at];
  if (!point) return null;
  const before = at > 0 ? points[at - 1] : undefined;
  return {
    title: point.label,
    rows: [{ label: name, value: euros(point.cents), swatch: "var(--cat-1)", line: true, strong: true }],
    note: before ? `${euros(point.cents - before.cents, true)} seit ${before.label}` : undefined,
  };
}

/** A cell of the grid of category by month: its amount, and the change since the column before in the same row. */
export function cellTip(row: string, columns: string[], values: (number | null)[], at: number, swatch?: string): Tip {
  const cents = values[at] ?? null;
  const before = at > 0 ? (values[at - 1] ?? null) : null;
  const empty = cents === null || cents === 0;
  return {
    title: columns[at] ?? "",
    rows: [{ label: row, value: empty ? "nichts" : euros(cents), swatch, strong: true }],
    note: at > 0 && !empty && before !== null && before !== 0 ? `${euros(cents - before, true)} zu ${columns[at - 1] ?? ""}` : undefined,
  };
}

/** A column of the bridge: a balance, or a step with where it starts and where it leaves the balance. */
export function bridgeTip(label: string, cents: number, span: { from: number; to: number }, step: boolean, swatch: string): Tip {
  if (!step) return { title: label, rows: [{ label: "Kontostand", value: euros(cents), swatch, strong: true }] };
  return {
    title: label,
    rows: [
      { label: cents >= 0 ? "Plus" : "Minus", value: euros(cents, true), swatch, strong: true },
      { label: "Stand davor", value: euros(span.from) },
      { label: "Stand danach", value: euros(span.to) },
    ],
  };
}

/** A month of a recurring payment: its state and, where booked, its amount. */
export function monthTip(label: string, word: string, cents: number | null | undefined): Tip {
  return { title: label, rows: [{ label: word, value: cents ? euros(cents) : "", strong: true }] };
}

/** A day of the strip: its money out, and its money in where there was some. */
export function dayTip(label: string, out: number, income: number): Tip {
  const rows: TipRow[] = [{ label: "Ausgaben", value: euros(out), swatch: "var(--cat-3)", strong: true }];
  if (income > 0) rows.push({ label: "Eingänge", value: euros(income, true), swatch: "var(--ok)" });
  return { title: label, rows };
}
