// The way to the next salary as a course over the days: what is left on each, stepping down at a payment and up at a
// salary. Its shape on an axis of euros, the amounts written on it, the places of the payments under it, and the words
// of its figures and days. All of it whole cents in and pixels or text out, nothing drawn here.
import type { AheadRow, ExpectedDayRow, ExpectedPaymentRow } from "../bindings";

const round = (value: number) => Math.round(value * 10) / 10;
const sumOf = (payments: ExpectedPaymentRow[]) => payments.reduce((sum, one) => sum + one.cents, 0);

/** A corner of the course. `rises`: the way to it is a salary. */
export type Corner = { x: number; cents: number; rises: boolean };

/** The corners of the days: down the everyday spending to a day, then straight down or up by what is due on it. */
export function corners(days: ExpectedDayRow[], xs: number[], salaries: string[]): Corner[] {
  const out: Corner[] = [];
  const add = (corner: Corner) => {
    const from = out[out.length - 1];
    // Where the course passes zero it gets a corner, so what is short begins exactly there.
    if (from && from.cents * corner.cents < 0) out.push({ x: from.x + ((corner.x - from.x) * from.cents) / (from.cents - corner.cents), cents: 0, rises: corner.rises });
    out.push(corner);
  };
  for (const [at, day] of days.entries()) {
    const [x, due] = [xs[at] ?? 0, sumOf(day.payments)];
    add({ x, cents: day.balance - due, rises: false });
    if (due !== 0) add({ x, cents: day.balance, rises: due > 0 && salaries.includes(day.day) });
  }
  return out;
}

export type Tone = "left" | "short" | "salary";
/** The course as lines, each of one tone, and the areas between it and zero: what is left, and what is missing. */
export type Course = { lines: { tone: Tone; path: string }[]; left: string; missing: string };

export function course(points: Corner[], y: (cents: number) => number): Course {
  const lines: Course["lines"] = [];
  for (const [at, to] of points.entries()) {
    const from = points[at - 1];
    if (!from) continue;
    const tone: Tone = to.rises ? "salary" : from.cents <= 0 && to.cents <= 0 ? "short" : "left";
    const last = lines[lines.length - 1];
    if (last?.tone === tone) last.path += ` L${round(to.x)},${round(y(to.cents))}`;
    else lines.push({ tone, path: `M${round(from.x)},${round(y(from.cents))} L${round(to.x)},${round(y(to.cents))}` });
  }
  const area = (held: (cents: number) => number) => {
    const [first, last] = [points[0], points[points.length - 1]];
    if (!first || !last || points.every((point) => held(point.cents) === 0)) return "";
    const edge = points.map((point) => `L${round(point.x)},${round(y(held(point.cents)))}`).join(" ");
    return `M${round(first.x)},${round(y(0))} ${edge} L${round(last.x)},${round(y(0))} Z`;
  };
  return { lines, left: area((cents) => Math.max(0, cents)), missing: area((cents) => Math.min(0, cents)) };
}

/** What a day's balance is made of: the accounts as last known, what came and went by payments, and the everyday. */
export type Parts = { incoming: number; paid: number; payments: number; everyday: number };

/** The parts of the balance of the day at `at`. They add up to it to the cent. */
export function partsOf(ahead: AheadRow, at: number): Parts {
  const all = [...ahead.due, ...ahead.days.slice(0, at + 1)].flatMap((day) => day.payments);
  const incoming = sumOf(all.filter((one) => one.cents > 0));
  const out = all.filter((one) => one.cents < 0);
  const paid = -sumOf(out);
  return { incoming, paid, payments: out.length, everyday: ahead.balance + incoming - paid - (ahead.days[at]?.balance ?? ahead.balance) };
}

/** A point of the course whose amount is written there, and the size of an amount with the ends of the plot. */
export type ValueAt = { x: number; y: number; below: boolean };
export type ValueRoom = { width: number; height: number; left: number; right: number };

/** How far from its point an amount may stand, the nearest first. */
const LIFTS_PX = [5, 17, 29];

/**
 * The places of the amounts on the course, each above it, or `below` it where the area of what is missing lies above:
 * right of its point, where the course falls away, else left of it. The first has its place
 * before the others, and one that would lie on the course or on another amount has none.
 */
export function placeValues(values: ValueAt[], line: { x: number; y: number }[], room: ValueRoom): ({ left: number; top: number } | null)[] {
  const taken: { left: number; top: number }[] = [];
  return values.map(({ x, y, below }) => {
    const places = LIFTS_PX.flatMap((lift) => [x + 5, x - room.width + 5].map((left) => ({ left, top: below ? y + lift : y - lift - room.height })));
    const free = places.find((place) => place.left >= room.left && place.left + room.width <= room.right && !crosses(line, place, room) && taken.every((other) => Math.abs(other.left - place.left) >= room.width || Math.abs(other.top - place.top) >= room.height));
    if (free) taken.push(free);
    return free ?? null;
  });
}

/** Whether the line runs through a box, looked at closely enough for its height. */
function crosses(line: { x: number; y: number }[], { left, top }: { left: number; top: number }, { width, height }: ValueRoom): boolean {
  return line.some((to, at) => {
    const from = line[at - 1];
    if (!from) return false;
    const steps = Math.max(1, Math.ceil(Math.max(Math.abs(to.x - from.x), Math.abs(to.y - from.y)) / 4));
    return Array.from({ length: steps + 1 }, (_, n) => n / steps).some((part) => {
      const [x, y] = [from.x + (to.x - from.x) * part, from.y + (to.y - from.y) * part];
      return x > left && x < left + width && y > top && y < top + height;
    });
  });
}

/** The Mondays among the days that keep `apart` px from both ends, for the axis of the days. */
export function mondays(days: ExpectedDayRow[], xs: number[], apart: number): { day: string; x: number }[] {
  const [first, last] = [xs[0] ?? 0, xs[xs.length - 1] ?? 0];
  return days.flatMap(({ day }, at) => {
    const x = xs[at] ?? 0;
    return new Date(`${day}T00:00:00Z`).getUTCDay() === 1 && x - first >= apart && last - x >= apart ? [{ day, x }] : [];
  });
}

/** The places of the days from `left` to `right`, today at the first and the last day at the second. */
export function placesOf(count: number, left: number, right: number): number[] {
  return Array.from({ length: count }, (_, at) => (count < 2 ? left : left + (at * (right - left)) / (count - 1)));
}

/** The room of the tags: how many rows they have, how wide one is, and how wide the chart is. */
export type TagRoom = { rows: number; tag: number; width: number };
export type Tag = { x: number; left: number; row: number | null };

/**
 * The places of the tags under the course. Each stands right of the line that runs down to it, at the right edge left of
 * it, in the highest row where it lies over no other tag and no line. They are set from the last day to the first, so an
 * earlier tag goes below a later one and its line runs down free beside it. Where more meet than there are rows the
 * lightest gives way: its row is null, and it keeps its dot on the course.
 */
export function placeTags(entries: { x: number; weight: number }[], room: TagRoom): Tag[] {
  const kept = new Set(entries.keys());
  for (;;) {
    const placed = placedOnce(entries, kept, room);
    const without = [...kept].find((at) => placed[at]?.row === null);
    if (without === undefined) return placed;
    const near = [...kept].filter((at) => Math.abs((entries[at]?.x ?? 0) - (entries[without]?.x ?? 0)) < room.tag);
    kept.delete(near.reduce((least, at) => ((entries[at]?.weight ?? 0) < (entries[least]?.weight ?? 0) ? at : least), without));
  }
}

function placedOnce(entries: { x: number }[], kept: Set<number>, { rows, tag, width }: TagRoom): Tag[] {
  const placed: Tag[] = entries.map(({ x }) => ({ x, left: x + tag <= width ? x : Math.max(0, x - tag), row: null }));
  for (let at = placed.length - 1; at >= 0; at -= 1) {
    const one = placed[at];
    if (!one || !kept.has(at)) continue;
    const others = placed.filter((other) => other.row !== null);
    const row = Array.from({ length: rows }, (_, n) => n).find((candidate) => others.every((other) => areApart(one, candidate, other, tag)));
    if (row !== undefined) one.row = row;
  }
  return placed;
}

/** Whether a tag in `row` leaves another alone: side by side in one row, else the line of the lower passes the upper. */
function areApart(one: Tag, row: number, other: Tag, tag: number): boolean {
  const theirs = other.row ?? 0;
  if (theirs === row) return other.left + tag <= one.left || one.left + tag <= other.left;
  const [upper, lower] = theirs < row ? [other, one] : [one, other];
  return lower.x <= upper.left || lower.x >= upper.left + tag;
}

/** An estimate says no cents: in tens of euros, and what is left is never rounded up. */
export function aboutEuros(cents: number, rounding: "down" | "near" = "down"): string {
  const step = Math.abs(cents) < 10_000 ? 100 : 1_000;
  const rounded = (rounding === "down" ? Math.floor(cents / step) : Math.round(cents / step)) * step;
  return `${rounded < 0 ? "-" : ""}${Math.abs(rounded / 100).toLocaleString("de-DE")} €`;
}

const shortDay = (iso: string) => `${iso.slice(8, 10)}.${iso.slice(5, 7)}.`;

const WEEKDAYS = ["So", "Mo", "Di", "Mi", "Do", "Fr", "Sa"];
/** "Mi 11.11." */
export const dayOfWeek = (iso: string) => `${WEEKDAYS[new Date(`${iso}T00:00:00Z`).getUTCDay()]} ${shortDay(iso)}`;

/** "Verfügbar bis zum Gehalt am 28.11.", or that it will not last. */
export function availableTitle(ahead: AheadRow): string {
  const [next] = ahead.salaries;
  const until = next ? `bis zum Gehalt am ${shortDay(next)}` : "in den nächsten 30 Tagen";
  return ahead.lowest.balance < 0 ? `Es fehlen ${until}` : `Verfügbar ${until}`;
}

/** The span of the lowest day, or nothing where it is no wider than the rounding. */
export function spanSentence(lowest: ExpectedDayRow): string | null {
  // What is missing is told as an amount, the smaller first.
  const [low, high] = lowest.high < 0 ? [aboutEuros(-lowest.high, "near"), aboutEuros(-lowest.low, "near")] : [aboutEuros(lowest.low), aboutEuros(lowest.high)];
  return low === high ? null : `Je nach Ausgaben zwischen ${low} und ${high}.`;
}

/** What was due after the last statement, already taken off. */
export function dueSentence(ahead: AheadRow): string | null {
  const count = ahead.due.reduce((sum, day) => sum + day.payments.length, 0);
  if (count === 0) return null;
  return `${count === 1 ? "Eine fällige Zahlung" : `${count} fällige Zahlungen`} seit dem ${shortDay(ahead.known)} ${count === 1 ? "ist" : "sind"} schon eingerechnet.`;
}

/** One day "21.11.", days of one month "08. bis 12.11.", else "28.11. bis 02.12.". */
export function windowWords(earliest: string, latest: string): string {
  if (earliest === latest) return shortDay(earliest);
  return earliest.slice(0, 7) === latest.slice(0, 7) ? `${earliest.slice(8, 10)}. bis ${shortDay(latest)}` : `${shortDay(earliest)} bis ${shortDay(latest)}`;
}

/** The payments of a day as one tag: the name of one, or how many. */
export function tagOf(payments: ExpectedPaymentRow[]): { name: string; amount: string; when: string; moved: boolean; incoming: boolean } | null {
  const first = payments[0];
  if (!first) return null;
  const sum = sumOf(payments);
  const about = payments.some((one) => one.about) ? "etwa " : "";
  const amount = `${about}${sum > 0 ? "+" : "-"}${Math.abs(sum / 100).toLocaleString("de-DE", { maximumFractionDigits: 0 })} €`;
  const alone = payments.length === 1;
  return {
    name: alone ? (first.moved ? `Umbuchung ${first.name}` : first.name) : `${payments.length} Zahlungen`,
    amount,
    when: alone ? windowWords(first.earliest, first.latest) : "",
    moved: payments.every((one) => one.moved),
    incoming: sum > 0,
  };
}
