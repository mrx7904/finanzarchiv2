import type { BookingFilter } from "../bindings";

/** "25.11.2026" from an ISO day, without the time zone moving it. */
export function formatIsoDay(iso: string): string {
  const [year, month, day] = iso.split("-");
  return year && month && day ? `${day}.${month}.${year}` : iso;
}

/** The line under an account: the bank's last balance with its day, or that none was read. */
export function bankLine(bankBalance: string | null | undefined, bankDay: string | null | undefined): string {
  if (bankBalance == null || bankDay == null) return "Noch kein Kontoauszug gelesen";
  return `Laut Bank am ${formatIsoDay(bankDay)}: ${bankBalance}`;
}

/** Who a booking is with: its party, else the other side the bank printed, else its kind. */
export function bookingWho(party: string | null | undefined, otherSide: string | null | undefined, kind: string): string {
  return party ?? otherSide ?? kind;
}

/** The filter of "Umsätze" from the fields of the view, empty fields left out. */
/** `category` "none" is "Ohne Kategorie"; `direction` "in", "out" or "moves" (#64). */
export function bookingFilter(account: number | null, from: string, to: string, category: string, text: string, offset: number, limit = 200, direction = "", document = ""): BookingFilter {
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

/** The path in the top bar: "Konten › <Konto> › Umsätze", each earlier segment leads back. */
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

/** The line of a document card: kind, number, day, amount, whichever were read. */
export function cardLine(kind: string, number: string | null | undefined, day: string | null | undefined, amount: string | null | undefined): string {
  return [kind, number ? `Nr. ${number}` : null, day ? formatIsoDay(day) : null, amount].filter(Boolean).join(" · ");
}

/** Cents as the window shows them, money in with a "+" and money out without a sign (rule 13). */
export function amountText(cents: number, incoming = cents > 0): string {
  const magnitude = Math.abs(cents);
  const euros = Math.floor(magnitude / 100).toLocaleString("de-DE");
  const text = `${euros},${String(magnitude % 100).padStart(2, "0")} €`;
  return incoming ? `+${text}` : text;
}


/** An account against its bank: "stimmt", "prüfen" when something does not match, "ohne Bank" without a balance of it. */
export function accountState(account: { findings: string[]; bankBalance?: string | null }): { tone: "ok" | "warn" | "neutral"; label: string } {
  if (account.findings.length > 0) return { tone: "warn", label: "prüfen" };
  if (!account.bankBalance) return { tone: "neutral", label: "ohne Bank" };
  return { tone: "ok", label: "stimmt" };
}

const MONTH_NAMES = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];

/**
 * The choices of "Zeitraum" in "Umsätze" (#64): every year, below the chosen year each of its months, and "Von … bis …"
 * for two dates. A period is "" (any time), "2026", "2026-03" or "range".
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

/** The words of a period as its mark says it. */
export function periodLabel(period: string, from: string, to: string): string {
  if (period === "range") return `${from ? formatIsoDay(from) : "…"} bis ${to ? formatIsoDay(to) : "…"}`;
  if (/^\d{4}-\d{2}$/.test(period)) return `${MONTH_NAMES[Number(period.slice(5, 7)) - 1] ?? period} ${period.slice(0, 4)}`;
  return period;
}

/** The filter "Beleg" of Umsätze (#63): the core decides which spending counts as without one. */
export const DOCUMENT_CHOICES: { value: string; label: string }[] = [
  { value: "", label: "Jeder Beleg" },
  { value: "with", label: "Mit Beleg" },
  { value: "without", label: "Ohne Beleg" },
];

export const DIRECTIONS: { value: string; label: string }[] = [
  { value: "", label: "Jede Richtung" },
  { value: "in", label: "Eingänge" },
  { value: "out", label: "Ausgänge" },
  { value: "moves", label: "Umbuchungen" },
];

/** "120 von 2.331 Buchungen": how many show of how many the filters find. */
/** How many month columns fit the room (#87): the most, up to six, that stay at least 520 px wide. */
export const MONTH_COLUMN = { least: 520, most: 760, gap: 16, max: 6 } as const;
export function monthCount(width: number): number {
  for (let count = MONTH_COLUMN.max; count > 1; count -= 1) if ((width - (count - 1) * MONTH_COLUMN.gap) / count >= MONTH_COLUMN.least) return count;
  return 1;
}

/** "306 Buchungen in 13 Monaten", the line of counts of the months shown. */
export function monthsLine(total: number, months: number): string {
  return `${total.toLocaleString("de-DE")} ${total === 1 ? "Buchung" : "Buchungen"} in ${months} ${months === 1 ? "Monat" : "Monaten"}`;
}
