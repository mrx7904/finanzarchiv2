// The period of a year and the name of a month of the salary, for Start and the page "Gehalt" (#38, #65).

type Sum = { cents: number; count: number };

/** The last month (0 to 11) with a booking, -1 for a year without any. */
export function lastMonth(income: Sum[], spending: Sum[]): number {
  for (let month = 11; month >= 0; month -= 1) if ((income[month]?.count ?? 0) + (spending[month]?.count ?? 0) > 0) return month;
  return -1;
}

const MONTHS = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];

/** "Januar bis Oktober", the months a figure covers. */
export function periodWords(last: number): string {
  if (last < 0) return "";
  return last === 0 ? "Januar" : `Januar bis ${MONTHS[last]}`;
}

/** "Januar 2026" of a month `YYYY-MM`. */
export function salaryMonthLabel(month: string): string {
  return `${MONTHS[Number(month.slice(5, 7)) - 1] ?? month} ${month.slice(0, 4)}`;
}

