// The geometry of the chart pieces of #84 and the sentence each says to a screen reader. Pure functions, tested in
// charts.test.ts. A piece takes its figures ready from the core: what is computed here is where a mark stands and how
// it is described, never a sum, a share of a budget or a rule of the archive.
import { euros, wholeEuros } from "./amount";

/** The labelled lines of an axis: round amounts in cents that hold every value and zero. */
export type Ticks = { ticks: number[]; low: number; high: number };

const NICE = [1, 2, 2.5, 5, 10];

/** Round lines from the lowest to the highest value, zero always among them, about `count` steps apart. */
export function axisTicks(values: number[], count = 4): Ticks {
  const low = Math.min(0, ...values);
  const high = Math.max(0, ...values);
  const span = high - low || 100;
  const raw = span / Math.max(1, count);
  const magnitude = 10 ** Math.floor(Math.log10(raw));
  const step = Math.max(100, (NICE.find((nice) => nice * magnitude >= raw) ?? 10) * magnitude);
  const first = Math.floor(low / step) * step;
  const last = Math.max(first + step, Math.ceil(high / step) * step);
  const ticks: number[] = [];
  for (let at = first; at <= last + step / 2; at += step) ticks.push(Math.round(at));
  return { ticks, low: first, high: last };
}

/** Where a value stands between the ends of the axis, from 0 at the bottom to 1 at the top. */
export function share(value: number, { low, high }: Pick<Ticks, "low" | "high">): number {
  return high === low ? 0 : (value - low) / (high - low);
}

/** The color of the category at this place of the order: the strongest gray for the first, the last gray for the rest. */
export function rampColor(index: number): string {
  return `var(--cat-${Math.min(Math.max(index, 0), 5) + 1})`;
}

/** The parts of a stack from the bottom, each with its bottom and height as shares of the axis. */
export function stack(parts: number[], axis: Pick<Ticks, "low" | "high">): { index: number; bottom: number; height: number }[] {
  let below = 0;
  return parts.flatMap((cents, index) => {
    if (cents <= 0) return [];
    const part = { index, bottom: share(below, axis), height: share(below + cents, axis) - share(below, axis) };
    below += cents;
    return [part];
  });
}

/** A bridge from balance to balance: where each column of the steps starts and ends, the balances standing on zero. */
export function bridge(start: number, steps: number[], end: number): { from: number; to: number }[] {
  let running = start;
  const between = steps.map((cents) => {
    const from = running;
    running += cents;
    return { from, to: running };
  });
  return [{ from: 0, to: start }, ...between, { from: 0, to: end }];
}

/** The step of the ramp for a cell of the grid of category by month: 1 for the largest, 6 for the smallest, none for nothing. */
export function heatLevel(cents: number | null, largest: number): number | null {
  if (cents === null || cents <= 0 || largest <= 0) return null;
  return 6 - Math.min(5, Math.floor((cents / largest) * 6));
}

/** The text on a cell of that step: the panel color on the three strong grays, the ink on the three light ones. */
export function heatText(level: number): string {
  return level <= 3 ? "var(--surface)" : "var(--fg)";
}

/** Every how many columns a label stands, so at most `most` labels share the axis. */
export function labelEvery(count: number, most = 12): number {
  return Math.max(1, Math.ceil(count / most));
}

/** A course through the values in a box of `width` × `height`, and the area under it to the bottom. */
export function coursePath(values: number[], width: number, height: number, axis?: Pick<Ticks, "low" | "high">): { line: string; area: string } {
  if (values.length === 0) return { line: "", area: "" };
  const ends = axis ?? { low: Math.min(...values), high: Math.max(...values) };
  const x = (at: number) => (values.length > 1 ? (at / (values.length - 1)) * width : width / 2);
  const y = (value: number) => round(height - (ends.high === ends.low ? 0.5 : share(value, ends)) * height);
  const points = values.map((value, at) => `${round(x(at))},${y(value)}`);
  const line = `M${points.join(" L")}`;
  return { line, area: `${line} L${round(x(values.length - 1))},${height} L${round(x(0))},${height} Z` };
}

function round(value: number): number {
  return Math.round(value * 10) / 10;
}

// The sentences. Each says what the chart shows and its figures, in German like every string of the window.

/** The highest and the lowest of labelled values; the first wins a tie. */
export function extremes(values: { label: string; cents: number }[]): { high: { label: string; cents: number }; low: { label: string; cents: number } } | null {
  const first = values[0];
  if (!first) return null;
  let high = first;
  let low = first;
  for (const value of values) {
    if (value.cents > high.cents) high = value;
    if (value.cents < low.cents) low = value;
  }
  return { high, low };
}

/** A chart of columns: its title, the span, the highest and the lowest column, in euros or as counts. */
export function columnsSentence(title: string, columns: { label: string; cents: number }[], format: (value: number) => string = euros): string {
  const ends = extremes(columns);
  if (!ends) return `${title}: keine Werte.`;
  const span = columns.length > 1 ? `${columns[0]?.label} bis ${columns.at(-1)?.label}` : (columns[0]?.label ?? "");
  return `${title}, ${span}: am höchsten ${ends.high.label} mit ${format(ends.high.cents)}, am niedrigsten ${ends.low.label} mit ${format(ends.low.cents)}.`;
}

/** A course: from the first to the last value, and its highest point. */
export function courseSentence(title: string, points: { label: string; cents: number }[]): string {
  const first = points[0];
  const last = points.at(-1);
  const ends = extremes(points);
  if (!first || !last || !ends) return `${title}: keine Werte.`;
  return `${title}: von ${euros(first.cents)} (${first.label}) auf ${euros(last.cents)} (${last.label}), am höchsten ${euros(ends.high.cents)} (${ends.high.label}).`;
}

/** Two series side by side: their totals and the column where they lie furthest apart. */
export function pairedSentence(title: string, names: [string, string], columns: { label: string; a: number; b: number }[]): string {
  if (columns.length === 0) return `${title}: keine Werte.`;
  const sum = (pick: (column: { a: number; b: number }) => number) => columns.reduce((total, column) => total + pick(column), 0);
  const apart = columns.reduce((most, column) => (Math.abs(column.a - column.b) > Math.abs(most.a - most.b) ? column : most));
  return `${title}: ${names[0]} zusammen ${euros(sum((c) => c.a))}, ${names[1]} zusammen ${euros(sum((c) => c.b))}, am weitesten auseinander ${apart.label} mit ${euros(apart.a)} zu ${euros(apart.b)}.`;
}

/** The bridge: from the first balance by its steps to the last. */
export function bridgeSentence(title: string, start: { label: string; cents: number }, steps: { name: string; cents: number }[], end: { label: string; cents: number }): string {
  const named = steps.map((one) => `${one.name} ${euros(one.cents, true)}`).join(", ");
  return `${title}: ${start.label} ${euros(start.cents)}, ${named || "keine Bewegung"}, ${end.label} ${euros(end.cents)}.`;
}

/** The grid of category by month: how many cells, and the largest. */
export function gridSentence(title: string, rows: { name: string; values: (number | null)[] }[], columns: string[]): string {
  let top: { name: string; column: string; cents: number } | null = null;
  for (const row of rows) {
    for (const [at, cents] of row.values.entries()) {
      if (cents !== null && (!top || cents > top.cents)) top = { name: row.name, column: columns[at] ?? "", cents };
    }
  }
  if (!top) return `${title}: keine Werte.`;
  return `${title}, ${rows.length} Kategorien über ${columns.length} Spalten: am meisten ${top.name} im ${top.column} mit ${wholeEuros(top.cents)}.`;
}
