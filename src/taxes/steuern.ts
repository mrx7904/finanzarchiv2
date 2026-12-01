import type { TaxAloneRow, TaxCommuteRow_Serialize as TaxCommuteRow, TaxHomeofficeRow, TaxReckoningRow_Serialize as TaxReckoningRow } from "../bindings";

// The words of Steuern in four steps (#92). The core gives every amount with its parts; these write the parts as the
// line the owner reads, and pick the round top of the chart of the months. Nothing here reckons what counts.

export const MONTHS = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];
export const MONTH_LETTERS = ["J", "F", "M", "A", "M", "J", "J", "A", "S", "O", "N", "D"];

export function day(iso: string): string {
  return iso.split("-").reverse().join(".");
}

/** The reckoning of an entry in one line: "220,00 € × 20 % beruflich", "(1.440,00 € − 960,00 € erstattet) × 100 %",
 *  "nur der Lohnanteil: 310,00 € von 520,00 €". `work` is whether the share is one for work (Werbungskosten). */
export function reckoningLine(parts: TaxReckoningRow, work: boolean): string {
  const share = `${parts.sharePercent} %${parts.sharePercent < 100 ? (work ? " beruflich" : " Anteil") : ""}`;
  const refunded = parts.refunded.cents > 0;
  if (parts.kind === "noLabour") return `Lohnanteil fehlt, von ${parts.gross.text} zählt nichts`;
  if (parts.kind === "labour" && parts.labour) {
    const base = `nur der Lohnanteil: ${parts.labour.text} von ${parts.gross.text}`;
    if (!refunded && parts.sharePercent === 100) return base;
    return `${base}, ${refunded ? `(${parts.labour.text} − ${parts.refunded.text} erstattet)` : parts.labour.text} × ${share}`;
  }
  return refunded ? `(${parts.gross.text} − ${parts.refunded.text} erstattet) × ${share}` : `${parts.gross.text} × ${share}`;
}

/** The reckoning as a sentence for a screen reader. */
export function reckoningSentence(label: string, parts: TaxReckoningRow, counted: string, work: boolean): string {
  return `${label}: ${reckoningLine(parts, work).replace("×", "mal").replace("−", "weniger")}, es zählen ${counted}.`;
}

/** The Entfernungspauschale written out: "18 km × 150 Tage × 0,30 € = 810,00 €", with two rates the kilometres apart. */
export function commuteLine(way: TaxCommuteRow): string {
  const oneRate = way.restKm === 0 || way.firstRate.cents === way.restRate.cents;
  const parts = [oneRate ? `${way.km} km × ${way.days} Tage × ${way.firstRate.text} = ${way.full.text}` : `(${way.firstKm} km × ${way.firstRate.text} + ${way.restKm} km × ${way.restRate.text}) × ${way.days} Tage = ${way.full.text}`];
  if (way.cap) parts.push(`höchstens ${way.cap.text} ohne eigenes Auto`);
  if (way.employer.cents > 0) parts.push(`weniger ${way.employer.text} Zuschuss des Arbeitgebers`);
  return parts.join(" · ");
}

/** The rates of the year: two rates, or one from the first kilometre. */
export function ratesLine(way: TaxCommuteRow, year: number): string {
  return way.firstRate.cents === way.restRate.cents ? `Satz ${year}: ${way.firstRate.text} ab dem ersten Kilometer` : `Satz ${year}: ${way.firstRate.text} bis km 20, ${way.restRate.text} ab km 21`;
}

/** The Homeoffice-Pauschale written out: "60 Tage zu Hause × 6,00 €", at most the highest of the year. */
export function homeofficeLine(home: TaxHomeofficeRow): string {
  const line = `${home.days} Tage zu Hause × ${home.perDay.text} = ${home.full.text}`;
  return home.full.cents > home.max.cents ? `${line} · höchstens ${home.max.text} im Jahr` : line;
}

/** The values the axis of the months stands on: a month more than twice the next greatest is cut at the axis. */
export function monthsAxis(gross: number[]): { values: number[]; cut: number | null } {
  const sorted = [...gross].sort((a, b) => b - a);
  const [first = 0, second = 0] = sorted;
  if (second > 0 && first > second * 2) return { values: gross.filter((cents) => cents !== first), cut: gross.indexOf(first) };
  return { values: gross, cut: null };
}

/** One sentence for each section that has a document in one of the two years and none in the other. */
export function aloneSentence(alone: TaxAloneRow, running: boolean): string {
  const month = MONTHS[Number(alone.last.slice(5, 7)) - 1] ?? "";
  const still = running && alone.lacks > alone.has ? "fehlt noch" : "fehlt";
  return `Für ${alone.lacks} ${still} ein Beleg für ${alone.label}, ${alone.has} kam der letzte im ${month}.`;
}
