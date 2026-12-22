import type { AheadRow, ExpectedDayRow, ExpectedPaymentRow, NewsRow, PotsRow } from "../../bindings";
import { type Args, DAY_MS, euroText } from "../mockArchive";

const asked = (name: string) => new URLSearchParams(window.location.search).has(name);

const TODAY = Date.UTC(2026, 9, 31);
const iso = (at: number) => new Date(TODAY + at * DAY_MS).toISOString().slice(0, 10);

/** The last statement ends on the 28 October, three days before the today of the stand-in. */
const KNOWN = -3;
/** The 28 November. */
const SALARY = 28;
/** A usual week costs 180 €, a thrifty one 120 € and a dear one 260 €. */
const WEEK = { usual: 18_000, thrifty: 12_000, dear: 26_000 };
/** Weeks that differ much, shown with `&near`: the low end is soon below nothing. */
const UNEVEN_WEEK = { usual: 24_000, thrifty: 4_000, dear: 110_000 };

type Payment = { at: number; name: string; cents: number; moved?: boolean; about?: [number, number] };
const PAYMENTS: Payment[] = [
  { at: -1, name: "Beispiel Mobilfunk", cents: -1_499 },
  { at: 3, name: "Wohnbau Musterstadt eG", cents: -78_000 },
  { at: 5, name: "Tagesgeld", cents: -20_000, moved: true },
  { at: 5, name: "Beispiel Sportverein", cents: -2_400 },
  { at: 10, name: "Stadtwerke Musterstadt", cents: -8_500, about: [3, 4] },
  { at: 12, name: "Beispiel Internet", cents: -3_999 },
  { at: 15, name: "Beispiel Versicherung", cents: -6_240 },
  { at: 21, name: "Beispiel Musik", cents: -1_199 },
  { at: 24, name: "Beispiel Fondssparplan", cents: -10_000, moved: true },
  { at: SALARY, name: "Beispiel Software GmbH", cents: 259_440 },
];

function paymentRow({ at, name, cents, moved = false, about }: Payment): ExpectedPaymentRow {
  return { name, cents, text: `${cents > 0 ? "+" : ""}${euroText(cents)}`, incoming: cents > 0, moved, earliest: iso(at - (about?.[0] ?? 0)), latest: iso(at + (about?.[1] ?? 0)), exact: !about, about: Boolean(about) };
}

/** The same payments a month later, for the way past a salary that is near. */
const MONTH = 30;

/** `&short`: the money does not last until the salary. `&near`: the salary comes in two days, so the way goes on. */
function ahead(): AheadRow {
  const booked = asked("short") ? 98_350 : 241_230;
  const near = asked("near");
  const week = near ? UNEVEN_WEEK : WEEK;
  const next = near ? 2 : SALARY;
  const last = near ? next + MONTH : SALARY;
  const due = near ? PAYMENTS.flatMap((one) => (one.at === SALARY ? [{ ...one, at: next }, { ...one, at: last }] : [one])) : PAYMENTS;
  const spent = (week: number, at: number) => Math.floor((week * (at - KNOWN)) / 7);
  const day = (at: number): ExpectedDayRow => {
    const paid = due.filter((one) => one.at <= at).reduce((sum, one) => sum + one.cents, 0);
    return { day: iso(at), payments: due.filter((one) => one.at === at).map(paymentRow), balance: booked + paid - spent(week.usual, at), low: booked + paid - spent(week.dear, at), high: booked + paid - spent(week.thrifty, at) };
  };
  const days = Array.from({ length: last + 1 }, (_, at) => day(at));
  const lowest = days.slice(0, next).reduce((least, one) => (one.balance < least.balance ? one : least));
  return { today: iso(0), balance: booked, known: iso(KNOWN), salaries: near ? [iso(next), iso(last)] : [iso(next)], out: booked - (days[next - 1]?.balance ?? 0), lowest, due: [day(-1)], days, awaited: [{ name: "Gehaltsabrechnung November", earliest: iso(25), latest: iso(31) }] };
}

const POTS: PotsRow = {
  pots: [
    { kind: "giro", name: "Girokonto", cents: 241_230, text: "2.412,30 €", known: iso(KNOWN) },
    { kind: "savings", name: "Gespart", cents: 865_000, text: "8.650,00 €", known: iso(KNOWN) },
    { kind: "invested", name: "Angelegt", cents: 412_075, text: "4.120,75 €", known: "2026-10-01" },
  ],
  total: "15.183,05 €",
};

/** `&busy`: 60 documents came at once, as after a large import. */
function news(most: number): NewsRow {
  const documents: NewsRow["documents"] = [
    { document: 2, name: "Quittung Beispiel Markt", state: "waiting", line: "wartet auf Prüfung", day: iso(0) },
    { document: 1, name: "Rechnung Beispiel Musik 2026-10", state: "filed", line: "bezahlt am 21.10.2026", day: iso(0) },
    { document: 6, name: "Kontoauszug Girokonto 2026-10", state: "filed", line: "31 Buchungen, stimmt mit der Bank", day: iso(-1) },
  ];
  const many = asked("busy") ? Array.from({ length: 60 }, (_, n) => ({ document: 5000 + n, name: `Beispiel Dokument ${n + 1}`, state: "filed" as const, line: "abgelegt", day: iso(0) })) : [];
  const all = [...documents.filter((one) => !asked("calm") || one.state === "filed"), ...many];
  return { came: all.length, documents: all.slice(0, most), dearer: [{ booking: 11, name: "Beispiel Film", line: "seit Oktober 2026 2,00 € mehr" }] };
}

export const startAnswers: Record<string, (args: Args) => unknown> = {
  start_ahead: ahead,
  start_pots: () => POTS,
  start_news: (args) => news(Number(args?.most ?? 5)),
};

/** What waits nowhere: the lists that give Start its steps, without a reason for one. */
const CALM: Record<string, (answer: never) => unknown> = {
  review_groups: (answer: object) => ({ ...answer, waiting: 0 }),
  model_status: (answer: object) => ({ ...answer, installed: true, waiting: 0 }),
  list_folders: (answer: object[]) => answer.map((one) => ({ ...one, problem: null })),
  list_mailboxes: (answer: object[]) => answer.map((one) => ({ ...one, problem: null })),
  list_accounts: (answer: object[]) => answer.map((one) => ({ ...one, missingStatement: false })),
  list_orders: () => [],
  list_hints: () => [],
  overdue_invoices: () => 0,
};

/** `&calm`: a day where nothing waits, as most days are. */
export function calmAnswer(command: string, answer: unknown): unknown {
  const calm = asked("calm") ? CALM[command] : undefined;
  return calm ? calm(answer as never) : answer;
}
