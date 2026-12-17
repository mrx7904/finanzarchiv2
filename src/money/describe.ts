import { type BookingDirection, type BookingFilter, type CategoryRow, NOTHING_CHANGED } from "../bindings";

/** "25.11.2026" from an ISO day, without the time zone moving it. */
export function formatIsoDay(iso: string): string {
  const [year, month, day] = iso.split("-");
  return year && month && day ? `${day}.${month}.${year}` : iso;
}

export function bankLine(bankBalance: string | null | undefined, bankDay: string | null | undefined): string {
  if (bankBalance == null || bankDay == null) return "Noch kein Kontoauszug gelesen";
  return `Laut Bank am ${formatIsoDay(bankDay)}: ${bankBalance}`;
}

export function bookingWho(party: string | null | undefined, otherSide: string | null | undefined, kind: string): string {
  return party ?? otherSide ?? kind;
}

/** An empty field is left out of the filter. `category` "none" is "Ohne Kategorie"; `direction` "in", "out" or "moves". */
export function bookingFilter(account: number | null, from: string, to: string, category: string, text: string, offset: number, limit = 200, direction: BookingDirection | "" = "", document = ""): BookingFilter {
  return {
    account,
    from: from === "" ? null : from,
    to: to === "" ? null : to,
    category: category === "" || category === "none" ? null : Number(category),
    withoutCategory: category === "none" ? true : null,
    direction: direction === "" ? null : direction,
    document: document === "" ? null : document,
    text: text.trim() === "" ? null : text.trim(),
    offset,
    limit,
  };
}

/** "Konten › <Konto> › Umsätze", each earlier segment leads back. */
export function moneyPath(account: string | null, bookings: boolean, back: { toAccounts: () => void }) {
  const path: { label: string; onSelect?: () => void }[] = [{ label: "Konten", onSelect: bookings ? back.toAccounts : undefined }];
  if (bookings) {
    if (account) path.push({ label: account, onSelect: back.toAccounts });
    path.push({ label: account ? "Umsätze" : "Alle Umsätze" });
  }
  return path;
}

/** The heading of a party's year in an opened booking: "Testhaus Energie in 2026: 4 Umsätze, zusammen 254,00 € aus". */
export function partyYearLine(year: { party: string; year: number; count: number; sum: string; incoming: boolean }): string {
  const bookings = year.count === 1 ? "1 Umsatz" : `${year.count} Umsätze`;
  return `${year.party} in ${year.year}: ${bookings}, zusammen ${year.sum} ${year.incoming ? "ein" : "aus"}`;
}

/** Kind, number, day and amount, whichever were read. */
export function cardLine(kind: string, number: string | null | undefined, day: string | null | undefined, amount: string | null | undefined): string {
  return [kind, number ? `Nr. ${number}` : null, day ? formatIsoDay(day) : null, amount].filter(Boolean).join(" · ");
}

/** Money in with a "+" and money out without a sign, as rule 13 of knowledge/decision-views.md writes amounts. */
export function amountText(cents: number, incoming = cents > 0): string {
  const magnitude = Math.abs(cents);
  const euros = Math.floor(magnitude / 100).toLocaleString("de-DE");
  const text = `${euros},${String(magnitude % 100).padStart(2, "0")} €`;
  return incoming ? `+${text}` : text;
}

/** An amount the core wrote, money in with a "+". */
export function signedAmount(row: { incoming: boolean; amount: string }): string {
  return `${row.incoming ? "+" : ""}${row.amount}`;
}

export function bookingsWord(count: number): string {
  return count === 1 ? "Buchung" : "Buchungen";
}

/** The choice of a booking with its own category that takes the category of its party again. */
export const FOLLOW_PARTY = "party";

export function categoryOptions(categories: CategoryRow[]): { value: string; label: string }[] {
  return categories.map((row) => ({ value: String(row.id), label: row.name }));
}

export const MONTH_NAMES = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];

/**
 * Every year, below the chosen year each of its months, and "Von … bis …" for two dates. A period is "" (any time),
 * "2026", "2026-03" or "range".
 */
export function periodChoices(years: number[], period: string): { value: string; label: string }[] {
  const chosen = period.slice(0, 4);
  const choices: { value: string; label: string }[] = [{ value: "", label: "Jede Zeit" }];
  for (const year of years) {
    choices.push({ value: String(year), label: String(year) });
    if (String(year) === chosen) MONTH_NAMES.forEach((name, at) => choices.push({ value: `${year}-${String(at + 1).padStart(2, "0")}`, label: `${name} ${year}` }));
  }
  choices.push({ value: "range", label: "Von … bis …" });
  return choices;
}

/** The first and the last day of a period, ISO; "range" takes the two dates the owner typed. */
export function periodRange(period: string, from: string, to: string): { from: string; to: string } {
  if (period === "range") return { from, to };
  if (/^\d{4}$/.test(period)) return { from: `${period}-01-01`, to: `${period}-12-31` };
  if (/^\d{4}-\d{2}$/.test(period)) {
    const [year, month] = period.split("-").map(Number);
    const last = new Date(Date.UTC(year ?? 0, month ?? 1, 0)).getUTCDate();
    return { from: `${period}-01`, to: `${period}-${String(last).padStart(2, "0")}` };
  }
  return { from: "", to: "" };
}

export function periodLabel(period: string, from: string, to: string): string {
  if (period === "range") return `${from ? formatIsoDay(from) : "…"} bis ${to ? formatIsoDay(to) : "…"}`;
  if (/^\d{4}-\d{2}$/.test(period)) return `${MONTH_NAMES[Number(period.slice(5, 7)) - 1] ?? period} ${period.slice(0, 4)}`;
  return period;
}

/** The core decides which spending counts as without a document. */
export const DOCUMENT_CHOICES: { value: string; label: string }[] = [
  { value: "", label: "Jeder Beleg" },
  { value: "with", label: "Mit Beleg" },
  { value: "without", label: "Ohne Beleg" },
];

export const DIRECTIONS: { value: BookingDirection | ""; label: string }[] = [
  { value: "", label: "Jede Richtung" },
  { value: "in", label: "Eingänge" },
  { value: "out", label: "Ausgänge" },
  { value: "moves", label: "Umbuchungen" },
];

/** The direction a field of the filter chose, "" for every direction. */
export function chosenDirection(value: string): BookingDirection | "" {
  return DIRECTIONS.find((one) => one.value === value)?.value ?? "";
}

const MONTH_COLUMN = { least: 520, gap: 16, max: 6 } as const;

/** The most month columns, up to six, that stay at least 520 px wide in `width`. */
export function monthCount(width: number): number {
  for (let count = MONTH_COLUMN.max; count > 1; count -= 1) if ((width - (count - 1) * MONTH_COLUMN.gap) / count >= MONTH_COLUMN.least) return count;
  return 1;
}

/** "306 Buchungen in 13 Monaten". */
export function monthsLine(total: number, months: number): string {
  return `${total.toLocaleString("de-DE")} ${bookingsWord(total)} in ${months} ${months === 1 ? "Monat" : "Monaten"}`;
}

/** What "Kategorie für alle" says: the refusals by their count, else that none changed, else nothing. */
export function severalAnswer(refused: number, unchanged: number, picked: number) {
  if (refused > 0) return `${refused} von ${picked} Buchungen blieben, wie sie waren`;
  return unchanged === picked ? NOTHING_CHANGED : null;
}
