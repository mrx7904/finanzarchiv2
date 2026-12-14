import type { TaxAloneRow, TaxCommuteRow_Serialize as TaxCommuteRow, TaxHomeofficeRow, TaxProfileRow, TaxReckoningRow_Serialize as TaxReckoningRow } from "../bindings";
import { MONTH_NAMES } from "../money/describe";
import { centsText, typedCents } from "../money/hand";

// The words of Steuern. The core gives every amount with its parts, these write the parts as the line the owner reads,
// cut the chart of the months at a month far above the others, and read what the owner types.

/** The month 1 to 12 of an ISO day. */
export const monthOf = (day: string) => Number(day.slice(5, 7));

export const MONTH_LETTERS = ["J", "F", "M", "A", "M", "J", "J", "A", "S", "O", "N", "D"];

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

export function reckoningSentence(label: string, parts: TaxReckoningRow, counted: string, work: boolean): string {
  return `${label}: ${reckoningLine(parts, work).replace("×", "mal").replace("−", "weniger")}, es zählen ${counted}.`;
}

/** The Entfernungspauschale written out: "18 km × 150 Tage × 0,30 € = 810,00 €", with two rates the kilometres apart. */
export function commuteLine(way: TaxCommuteRow): string {
  const parts = [way.oneRate ? `${way.km} km × ${way.days} Tage × ${way.firstRate.text} = ${way.full.text}` : `(${way.firstKm} km × ${way.firstRate.text} + ${way.restKm} km × ${way.restRate.text}) × ${way.days} Tage = ${way.full.text}`];
  if (way.cap) parts.push(`höchstens ${way.cap.text} ohne eigenes Auto`);
  if (way.employer) parts.push(`weniger ${way.employer.text} Zuschuss des Arbeitgebers`);
  return parts.join(" · ");
}

export function ratesLine(way: TaxCommuteRow, year: number): string {
  return way.ratesAlike ? `Satz ${year}: ${way.firstRate.text} ab dem ersten Kilometer` : `Satz ${year}: ${way.firstRate.text} bis km 20, ${way.restRate.text} ab km 21`;
}

/** The Homeoffice-Pauschale written out: "60 Tage zu Hause × 6,00 €", and the highest of the year where it caps it. */
export function homeofficeLine(home: TaxHomeofficeRow): string {
  return home.capped ? homeofficeWithMax(home) : homeofficeDays(home);
}

/** The Homeoffice-Pauschale written out with the highest of the year, capped or not, as the profile names it. */
export function homeofficeWithMax(home: TaxHomeofficeRow): string {
  return `${homeofficeDays(home)} · höchstens ${home.max.text} im Jahr`;
}

const homeofficeDays = (home: TaxHomeofficeRow) => `${home.days} Tage zu Hause × ${home.perDay.text} = ${home.full.text}`;

/** How many times the next greatest a month may be before it is cut at the axis. */
const CUT_ABOVE = 2;

/** The values the axis of the months stands on: a month more than twice the next greatest is cut at the axis. */
export function monthsAxis(gross: number[]): { values: number[]; cut: number | null } {
  const sorted = [...gross].sort((a, b) => b - a);
  const [first = 0, second = 0] = sorted;
  if (second > 0 && first > second * CUT_ABOVE) return { values: gross.filter((cents) => cents !== first), cut: gross.indexOf(first) };
  return { values: gross, cut: null };
}

/** The sentence of a section that has a document in one of the two years and none in the other. */
export function aloneSentence(alone: TaxAloneRow, running: boolean): string {
  const month = MONTH_NAMES[monthOf(alone.last) - 1] ?? "";
  const still = running && alone.lacks > alone.has ? "fehlt noch" : "fehlt";
  return `Für ${alone.lacks} ${still} ein Beleg für ${alone.label}, ${alone.has} kam der letzte im ${month}.`;
}

/** The fields of the tax profile as the owner types them, numbers as text, read once when saved. */
export type ProfileTexts = { commuteKm: string; commuteDays: string; homeofficeDays: string; employerCommuteCents: string };

export function profileTexts(profile: TaxProfileRow): ProfileTexts {
  return {
    commuteKm: String(profile.commuteKm),
    commuteDays: String(profile.commuteDays),
    homeofficeDays: String(profile.homeofficeDays),
    employerCommuteCents: centsText(profile.employerCommuteCents),
  };
}

/** The profile from what was typed, or why not: whole numbers for kilometres and days, a German amount in euros. */
export function readProfile(texts: ProfileTexts, base: TaxProfileRow): { profile: TaxProfileRow } | { error: string } {
  const whole = (text: string) => (/^\d+$/.test(text.trim()) ? Number(text.trim()) : null);
  const km = whole(texts.commuteKm);
  if (km === null) return { error: "Bitte die Kilometer zur Arbeit als ganze Zahl eingeben, etwa 18." };
  const office = whole(texts.commuteDays);
  const home = whole(texts.homeofficeDays);
  if (office === null || home === null) return { error: "Bitte die Tage als ganze Zahl eingeben." };
  const cents = typedCents(texts.employerCommuteCents);
  if (cents === null || texts.employerCommuteCents.trim().startsWith("-")) return { error: "Bitte den Zuschuss als Betrag eingeben, etwa 12,50." };
  return { profile: { ...base, commuteKm: km, commuteDays: office, homeofficeDays: home, employerCommuteCents: cents } };
}

/** "Erstattet" and "Lohnanteil" of "Für die Steuer …" as German amounts, the labour empty when none is typed. */
export function assignmentAmounts(refunded: string, labour: string): { refundedCents: number; labourCents: number | null } | { error: string } {
  const amount = (text: string) => (text.trim().startsWith("-") ? null : typedCents(text.trim() === "" ? "0" : text));
  const refundedCents = amount(refunded);
  if (refundedCents === null) return { error: "Bitte „Erstattet“ als Betrag eingeben, etwa 1.234,56." };
  if (labour.trim() === "") return { refundedCents, labourCents: null };
  const labourCents = amount(labour);
  if (labourCents === null) return { error: "Bitte den Lohnanteil als Betrag eingeben, etwa 450,00." };
  return { refundedCents, labourCents };
}
