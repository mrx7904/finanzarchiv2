// The way to the next salary as a river: as wide as the money that is left, narrower with every payment. Its shape, the
// places of the payments under it, and the words of its figures and days. All of it whole cents in and pixels or text
// out, nothing drawn here.
import type { AheadRow, ExpectedDayRow, ExpectedPaymentRow } from "../bindings";

type Point = { x: number; expected: number; thrifty: number; steep: boolean };

/** One bank through its points in their order: where `bends` says so it runs as a bend from one to the next, else straight. */
function bank(points: Point[], y: (point: Point) => number, bends: (from: Point, to: Point) => boolean): string {
  return points
    .map((point, at) => {
      const from = points[at - 1];
      const here = `${round(point.x)},${round(y(point))}`;
      if (!from || !bends(from, point)) return `L${here}`;
      const between = round((from.x + point.x) / 2);
      return `C${between},${round(y(from))} ${between},${round(y(point))} ${here}`;
    })
    .join(" ");
}

const round = (value: number) => Math.round(value * 10) / 10;

export type River = {
  /** What is expected to be left, the figure above the river. */
  expected: string;
  /** What thrifty weeks leave, around it. */
  thrifty: string;
};

const LEAST_HALF_PX = 0.75;

/** The river of the days, `height` px at `most` cents. A day with nothing left is a thread. */
export function river(days: ExpectedDayRow[], xs: number[], height: number, most: number): River {
  const wide = (cents: number) => Math.max(LEAST_HALF_PX, (Math.max(0, cents) / Math.max(1, most)) * (height / 2));
  const points = days.map((day, at) => ({ x: xs[at] ?? 0, expected: wide(day.balance), thrifty: wide(day.high), steep: day.payments.length > 0 }));
  if (points.length < 2) return { expected: "", thrifty: "" };
  // A day with a payment narrows in a bend towards it: on the way back that is the bend out of it.
  const shape = (half: (point: Point) => number) => {
    const upper = bank(points, (point) => height / 2 - half(point), (_, to) => to.steep).replace(/^L/, "M");
    const lower = bank([...points].reverse(), (point) => height / 2 + half(point), (from) => from.steep);
    return `${upper} ${lower} Z`;
  };
  return { expected: shape((point) => point.expected), thrifty: shape((point) => point.thrifty) };
}

/**
 * The stretches of the way: what is left runs dark, and the day of a salary opens it again. Each from one day to
 * another, both included, so the next starts where the last ended.
 */
export function stretches(days: ExpectedDayRow[], salaries: string[]): { from: number; to: number; opens: boolean }[] {
  const out: { from: number; to: number; opens: boolean }[] = [];
  let from = 0;
  for (const at of salaries.map((salary) => days.findIndex((day) => day.day === salary)).filter((found) => found > 0)) {
    if (at - 1 > from) out.push({ from, to: at - 1, opens: false });
    out.push({ from: at - 1, to: at, opens: true });
    from = at;
  }
  if (from < days.length - 1) out.push({ from, to: days.length - 1, opens: false });
  return out;
}

/** The days with less than nothing left as lines at `y`, each at least from one day to the next. */
export function shortPath(days: ExpectedDayRow[], xs: number[], y: number): string {
  return days
    .slice(0, -1)
    .flatMap((day, at) => (day.balance < 0 && (days[at + 1]?.balance ?? 0) < 0 ? [`M${round(xs[at] ?? 0)},${round(y)} H${round(xs[at + 1] ?? 0)}`] : []))
    .join(" ");
}

/** The places of the days over a width, today at its left edge and the last day at its right one. */
export function placesOf(count: number, width: number): number[] {
  return Array.from({ length: count }, (_, at) => (count < 2 ? 0 : (at * width) / (count - 1)));
}

/** The room of the tags: how many rows they have, how wide one is, and how wide the river is. */
export type TagRoom = { rows: number; tag: number; width: number };
export type Tag = { x: number; left: number; row: number | null };

/**
 * The places of the tags under the river. Each stands right of the line that runs down to it, at the right edge left of
 * it, in the highest row where it lies over no other tag and no line. They are set from the last day to the first, so an
 * earlier tag goes below a later one and its line runs down free beside it. Where more meet than there are rows the
 * lightest gives way: its row is null, and it keeps its dot at the river.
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

/** "Verfügbar bis zum Gehalt am 28.11.", or that it will not last. */
export function availableTitle(ahead: AheadRow): string {
  const [next] = ahead.salaries;
  const until = next ? `bis zum Gehalt am ${shortDay(next)}` : "in den nächsten 30 Tagen";
  return ahead.lowest.balance < 0 ? `Es fehlen ${until}` : `Verfügbar ${until}`;
}

/** What lies on the accounts, and what of it still goes out. */
export function outSentence(ahead: AheadRow, balance: string): string {
  const stand = ahead.known < ahead.today ? `Am ${shortDay(ahead.known)} waren es` : "Heute sind es";
  if (ahead.out <= 0) return `${stand} ${balance}, und bis dahin geht nichts mehr raus.`;
  return `${stand} ${balance}. Davon gehen bis dahin etwa ${aboutEuros(ahead.out, "near")} raus.`;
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
  const sum = payments.reduce((total, one) => total + one.cents, 0);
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
