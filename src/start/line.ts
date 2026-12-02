// The geometry of the line of time of Start (#89): how many days fit the room and where today stands, and the rows of a
// lane so no two entries lie over each other. Pure, tested in line.test.ts.

/** The least width of a day: at S the line is calm and short, from M on a day has room for its entries. */
export const DAY_LEAST = { S: 26, wide: 38 } as const;

/** The days back and ahead that fit `width`: today at about a third, the next salary in reach where one is known. */
export function reach(width: number, wide: boolean, toSalary: number | null = null): { back: number; ahead: number; day: number } {
  const least = wide ? DAY_LEAST.wide : DAY_LEAST.S;
  const total = Math.max(3, Math.floor(width / least));
  let back = Math.floor((total - 1) / 3);
  let ahead = total - 1 - back;
  // The next salary stays in sight: the days back give way first, down to one.
  if (toSalary !== null && toSalary > ahead) {
    const missing = Math.min(toSalary - ahead, back - 1);
    back -= missing;
    ahead += missing;
  }
  return { back, ahead, day: width / (back + ahead + 1) };
}

/** An entry of a lane: the day it stands on and how many days its box spans. */
export type Placed = { day: number; span: number };

/**
 * The row of each entry, the earliest first, each in the first row free from its day on; an entry that finds none of
 * `rows` rows free is null and is drawn as a mark.
 */
export function placeRows(entries: Placed[], rows: number): (number | null)[] {
  const ends: number[] = [];
  const order = entries.map((entry, at) => ({ entry, at })).sort((a, b) => a.entry.day - b.entry.day || a.at - b.at);
  const out: (number | null)[] = entries.map(() => null);
  for (const { entry, at } of order) {
    let row = ends.findIndex((end) => end <= entry.day);
    if (row < 0 && ends.length < rows) row = ends.length;
    if (row < 0) continue;
    ends[row] = entry.day + Math.max(1, entry.span);
    out[at] = row;
  }
  return out;
}

/**
 * A crowded day in the list of Start at S (#95): the first `most` items and how many stand behind them. A start page
 * names what came, Dokumente lists it.
 */
export function foldDay<T>(items: T[], most: number): { shown: T[]; more: number } {
  return { shown: items.slice(0, most), more: Math.max(0, items.length - most) };
}

/** The words of the row that stands for the documents behind the first ones. */
export function moreDocuments(more: number): string {
  return more === 1 ? "und 1 weiteres Dokument" : `und ${more} weitere Dokumente`;
}

/** The days of a window in words: one day "21.11.", days of one month "08. bis 12.11.", else "28.11. bis 02.12." (#172). */
export function windowWords(earliest: string, latest: string): string {
  const short = (iso: string) => `${iso.slice(8, 10)}.${iso.slice(5, 7)}.`;
  if (earliest === latest) return short(earliest);
  return earliest.slice(0, 7) === latest.slice(0, 7) ? `${earliest.slice(8, 10)}. bis ${short(latest)}` : `${short(earliest)} bis ${short(latest)}`;
}

/** A line of steps through the heights of the days `from` to `to`: a height holds for its day, a day without one is left out. */
export function stepPath(heights: (number | null)[], from: number, to: number): string {
  const parts: string[] = [];
  for (let at = Math.max(0, from); at <= to; at += 1) {
    const y = heights[at];
    if (y === null || y === undefined) continue;
    parts.push(`${parts.length === 0 ? "M" : "L"}${at},${y} L${at + 1},${y}`);
  }
  return parts.join(" ");
}

/** The band between two lines of steps, closed: along the upper one and back along the lower one (#172). */
export function bandPath(upper: (number | null)[], lower: (number | null)[]): string {
  const days = upper.flatMap((y, at) => (y === null || lower[at] === null || lower[at] === undefined ? [] : [at]));
  if (days.length === 0) return "";
  const there = days.map((at) => `${at},${upper[at]} L${at + 1},${upper[at]}`).join(" L");
  const back = days.toReversed().map((at) => `${at + 1},${lower[at]} L${at},${lower[at]}`).join(" L");
  return `M${there} L${back} Z`;
}
