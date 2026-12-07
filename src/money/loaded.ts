// The end of the list can be reached twice before the first answer is shown, and both answers then start from the same
// month, so a month or a day that already stands is not joined again.

type Loaded<M, D> = { months: M[]; days: D[]; newer?: string | null };

export function appendMonths<M extends { month: string }, D extends { day: string }, T extends Loaded<M, D>>(before: T, next: T): T {
  const months = new Set(before.months.map((one) => one.month));
  const days = new Set(before.days.map((one) => one.day));
  return {
    ...next,
    months: [...before.months, ...next.months.filter((one) => !months.has(one.month))],
    days: [...next.days.filter((one) => !days.has(one.day)), ...before.days],
    newer: before.newer,
  };
}
