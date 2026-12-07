// The period of "Auswertungen": a year from the dropdown, or with the switch "Zeitraum" the months from one to another.
// The core takes both as whole months (`from` and `to` as `YYYY-MM`) and compares with the period before it, as many
// months just before, which for a year is the year before (knowledge/decision-evaluations.md). The window only names
// the months and keeps the choice.

/** Whole months, both `YYYY-MM` and both included. */
export type Months = { from: string; to: string };

const SHORT = ["Jan", "Feb", "Mär", "Apr", "Mai", "Jun", "Jul", "Aug", "Sep", "Okt", "Nov", "Dez"];
const LONG = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];

const pad = (value: number) => String(value).padStart(2, "0");

/** `YYYY-MM` of a year and a month counted from 0, which may run over the year either way. */
function monthKey(year: number, month: number): string {
  const at = year * 12 + month;
  return `${Math.floor(at / 12)}-${pad((((at % 12) + 12) % 12) + 1)}`;
}

function yearAndMonth(key: string): [number, number] {
  return [Number(key.slice(0, 4)), Number(key.slice(5, 7)) - 1];
}

export function yearMonths(year: number): Months {
  return { from: `${year}-01`, to: `${year}-12` };
}

export function wholeYear(months: Months): number | null {
  const [year, first] = yearAndMonth(months.from);
  const [lastYear, last] = yearAndMonth(months.to);
  return year === lastYear && first === 0 && last === 11 ? year : null;
}

/**
 * The months the fields offer, newest first: from January of the oldest year with bookings to the running month, or to
 * December of the newest year when that lies before it.
 */
export function monthOptions(years: number[], today: string): string[] {
  if (years.length === 0) return [];
  const oldest = Math.min(...years);
  const newest = Math.max(...years);
  const running = today.slice(0, 7);
  const last = `${newest}-12` < running ? `${newest}-12` : running;
  const out: string[] = [];
  for (let at = 0; ; at += 1) {
    const key = monthKey(oldest, at);
    if (key > last) break;
    out.push(key);
  }
  return out.reverse();
}

/** The last `count` months the fields offer, up to the newest. */
export function lastMonths(options: string[], count = 12): Months | null {
  const to = options[0];
  if (to === undefined) return null;
  return { from: options[Math.min(count, options.length) - 1] ?? to, to };
}

/** The months as they were kept, each still offered, else the last twelve. */
export function keptMonths(options: string[], from: string | null, to: string | null): Months | null {
  if (from && to && from <= to && options.includes(from) && options.includes(to)) return { from, to };
  return lastMonths(options);
}

/** A new first month: a last month before it moves along, so the period never runs backwards. */
export function withFrom(months: Months, from: string): Months {
  return { from, to: months.to < from ? from : months.to };
}

/** A new last month: a first month after it moves along. */
export function withTo(months: Months, to: string): Months {
  return { from: months.from > to ? to : months.from, to };
}

/** "November 2026" of `YYYY-MM`. */
export function monthName(key: string): string {
  const [year, month] = yearAndMonth(key);
  return `${LONG[month] ?? key} ${year}`;
}

/** How many months from `from` to `to`, both included. */
export function monthCount(months: Months): number {
  const [year, first] = yearAndMonth(months.from);
  const [lastYear, last] = yearAndMonth(months.to);
  return (lastYear - year) * 12 + last - first + 1;
}

type MonthOf = {
  key: string;
  /** Its first and last day, ISO. */
  first: string;
  end: string;
  /** Under a column: "Jan", or "Jan 26" where the period runs over a year's end and a year begins or the period does. */
  short: string;
  /** In a tip: "Januar 2026". */
  full: string;
};

export function monthsOf(months: Months): MonthOf[] {
  const [year, first] = yearAndMonth(months.from);
  const count = Math.max(0, monthCount(months));
  const crosses = months.from.slice(0, 4) !== months.to.slice(0, 4);
  return Array.from({ length: count }, (_, at) => {
    const key = monthKey(year, first + at);
    const [keyYear, month] = yearAndMonth(key);
    const short = SHORT[month] ?? key;
    return {
      key,
      first: `${key}-01`,
      end: lastDay(key),
      short: crosses && (month === 0 || at === 0) ? `${short} ${String(keyYear).slice(2)}` : short,
      full: monthName(key),
    };
  });
}

/** A year has the words of a year, a period of months names itself and "davor". */
type PeriodWords = {
  /** "2026", "März 2026", "Dezember 2025 bis November 2026". */
  title: string;
  /** After "in" or "von": "in 2026", "im März 2026", "von Dezember 2025 bis November 2026". */
  within: string;
  /** Beside a change: "zu 2025", "zum Zeitraum davor". */
  compared: string;
  /** Heads of the columns now and before: "2026" and "2025", "Zeitraum" and "Davor". */
  now: string;
  before: string;
  /** Head of the column of the change: "zu 2025", "Änderung". */
  change: string;
};

export function periodWords(months: Months): PeriodWords {
  const year = wholeYear(months);
  if (year !== null) return { title: String(year), within: `in ${year}`, compared: `zu ${year - 1}`, now: String(year), before: String(year - 1), change: `zu ${year - 1}` };
  const title = months.from === months.to ? monthName(months.from) : `${monthName(months.from)} bis ${monthName(months.to)}`;
  return { title, within: months.from === months.to ? `im ${title}` : `von ${title}`, compared: "zum Zeitraum davor", now: "Zeitraum", before: "Davor", change: "Änderung" };
}

/** The last day of a month `YYYY-MM`, ISO. */
export function lastDay(key: string): string {
  const [year, month] = yearAndMonth(key);
  return `${key}-${pad(new Date(Date.UTC(year, month + 1, 0)).getUTCDate())}`;
}

/** "Jan" of `YYYY-MM`. */
export function shortMonth(key: string): string {
  return SHORT[yearAndMonth(key)[1]] ?? key;
}
