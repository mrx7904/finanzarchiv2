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
