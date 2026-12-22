// The invented archive the stand-in of the core answers from, and its invented days.

export type Args = Record<string, unknown> | undefined;

const HOUR_MS = 3_600_000;
export const DAY_MS = 24 * HOUR_MS;

/** Cents as the core writes them, "-1.234,56 €". */
export function euroText(cents: number): string {
  return `${cents < 0 ? "-" : ""}${Math.floor(Math.abs(cents) / 100).toLocaleString("de-DE")},${String(Math.abs(cents) % 100).padStart(2, "0")} €`;
}

/** `top / bottom` rounded once, a half up, as `shares::half_up` of the core: whole numbers, `bottom` above zero. */
export function halfUp(top: number, bottom: number): number {
  return Math.floor((2 * top + bottom) / (2 * bottom));
}

/** A share in whole percent as `shares::percent` of the core, none of no whole. */
export function percentOf(part: number, whole: number): number | null {
  return whole > 0 ? halfUp(part * 100, whole) : null;
}

/** The cents of an amount as the core writes it, "1.234,56 €". */
export function centsOf(text: string): number {
  return Math.round(Number(text.replace(" €", "").replace(/\./g, "").replace(",", ".")) * 100);
}

/** The today of the evaluations and its month: what lies after it has no bookings yet. */
export const MOCK_TODAY = "2026-10-31";
export const MOCK_MONTH = MOCK_TODAY.slice(0, 7);

export function mockDay(day: string, by: number): string {
  return new Date(Date.parse(`${day}T00:00:00Z`) + by * DAY_MS).toISOString().slice(0, 10);
}

/** The months of `from` to `to` as the core takes them, a year by default, and the period before. */
export function mockPeriod(args: Args) {
  const from = String(args?.from ?? "2026-01");
  const to = String(args?.to ?? "2026-12");
  const keys: string[] = [];
  for (let at = Number(from.slice(0, 4)) * 12 + Number(from.slice(5, 7)) - 1; ; at += 1) {
    const key = `${Math.floor(at / 12)}-${String((at % 12) + 1).padStart(2, "0")}`;
    if (key > to) break;
    keys.push(key);
  }
  const first = `${from}-01`;
  const lastDay = new Date(Date.UTC(Number(to.slice(0, 4)), Number(to.slice(5, 7)), 0)).toISOString().slice(0, 10);
  const back = (day: string) => {
    const moved = new Date(Date.UTC(Number(day.slice(0, 4)), Number(day.slice(5, 7)) - 1 - keys.length, 1));
    const end = new Date(Date.UTC(moved.getUTCFullYear(), moved.getUTCMonth() + 1, 0)).getUTCDate();
    return `${moved.toISOString().slice(0, 8)}${String(Math.min(Number(day.slice(8, 10)), end)).padStart(2, "0")}`;
  };
  return { keys, first, lastDay, beforeFirst: back(first), beforeEnd: (end: string) => (end >= lastDay ? mockDay(first, -1) : back(end)) };
}

/** The weeks of a period, Monday to Sunday, cut at its ends. */
export function mockWeeks(first: string, last: string): [string, string][] {
  const weeks: [string, string][] = [];
  for (let from = first; from <= last; ) {
    const weekday = (new Date(`${from}T00:00:00Z`).getUTCDay() + 6) % 7;
    const sunday = mockDay(from, 6 - weekday);
    const to = sunday < last ? sunday : last;
    weeks.push([from, to]);
    from = mockDay(to, 1);
  }
  return weeks;
}

export const page = (title: string, lines: string[]) =>
  `data:image/svg+xml;utf8,${encodeURIComponent(
    `<svg xmlns="http://www.w3.org/2000/svg" width="595" height="842" viewBox="0 0 595 842"><rect width="595" height="842" fill="#fff"/><text x="48" y="80" font-family="Segoe UI, sans-serif" font-size="22" font-weight="600">${title}</text>${lines
      .map((line, at) => `<text x="48" y="${140 + at * 26}" font-family="Segoe UI, sans-serif" font-size="13" fill="#333">${line}</text>`)
      .join("")}</svg>`,
  )}`;

export const documents = [
  { id: 1, name: "Rechnung Beispiel Musik 2026-03", kind: "invoice", state: "filed", importedAt: new Date(Date.now() - DAY_MS).toISOString(), originalName: "rechnung-0815.pdf" },
  { id: 2, name: "Quittung Beispiel Markt 2026-03-11", kind: "receipt", state: "waiting", importedAt: "2026-03-11T17:20:00Z", originalName: "scan_0031.pdf", day: "2026-03-11" },
  { id: 3, name: "Kontoauszug Girokonto 2026-02", kind: "statement", state: "filed", importedAt: "2026-03-02T09:00:00Z", originalName: "auszug_02_2026.pdf", day: "2026-02-27" },
  { id: 4, name: "Rechnung Stadtwerke Musterstadt 2026-02", kind: "invoice", state: "filed", importedAt: "2026-02-20T10:00:00Z", originalName: "SW-2026-0413.pdf" },
  { id: 5, name: "Gehaltsabrechnung 2026-02", kind: "payslip", state: "open", importedAt: "2026-03-01T07:00:00Z", originalName: "lohn_02.pdf", day: "2026-02-01" },
  { id: 6, name: "Jahresauszug Depot 2025", kind: "statement", state: "filed", importedAt: "2026-01-10T09:00:00Z", originalName: "depot_2025.pdf", day: "2025-12-31" },
  // A statement exported as CSV, shown as a table in place of a page.
  { id: 7, name: "Kontoauszug Girokonto 2026-01", kind: "statement", state: "filed", importedAt: "2026-02-01T08:00:00Z", originalName: "umsaetze_girokonto.csv", day: "2026-01-30" },
  // An invoice a friend paid, and the owner transferred her about half of it in three parts.
  { id: 8, name: "Rechnung Beispiel Reisen 2026-03", kind: "invoice", state: "filed", importedAt: "2026-03-03T09:00:00Z", originalName: "reise-2026-118.pdf", day: "2026-03-02" },
  // `&rows=5000`: as many documents more, for the measurement of a long list.
  ...Array.from({ length: Number(new URLSearchParams(window.location.search).get("rows") ?? 0) }, (_, at) => ({ id: 1000 + at, name: `Rechnung Beispiel Handel ${String(at + 1).padStart(4, "0")}`, kind: "invoice", state: "filed", importedAt: new Date(Date.UTC(2025, 0, 1) - at * HOUR_MS).toISOString(), originalName: `rechnung-${at + 1}.pdf` })),
].map((row) => ({ ...row, fileType: row.id === 7 ? "csv" : "pdf", pages: row.id === 6 ? 32 : row.id === 7 ? 1 : row.kind === "statement" ? 3 : 1, textState: row.id === 7 ? "table" : "text", nameByOwner: false, arrival: null, paired: null, ...payment(row.id) }));

// Document 1 is paid, 4 is overdue, 8 was paid by another person until "Rückgängig". `outside`: the invoices an
// account without statements paid.
export const paid = {
  by: { 8: { name: "Erika Beispiel", share: "599,50 €", day: "2026-06-28" } } as Record<number, { name: string; share: string; day: string }>,
  outside: [] as number[],
};
function payment(id: number) {
  const none = { paidBy: null, ownShare: null, paidOutside: false };
  return id === 1 ? { payment: "paid", paymentDay: "2026-03-05", ...none } : id === 4 ? { payment: "overdue", paymentDay: "2026-03-06", ...none } : id === 8 ? { payment: "overdue", paymentDay: "2026-03-16", ...none } : { payment: null, paymentDay: null, ...none };
}
const STATE_MARKS: Record<string, { tone: string; label: string }> = { filed: { tone: "ok", label: "bestätigt" }, waiting: { tone: "warn", label: "prüfen" }, held: { tone: "warn", label: "prüfen" } };
const PAYMENT_MARKS: Record<string, { tone: string; label: string }> = { paid: { tone: "ok", label: "bezahlt" }, credited: { tone: "ok", label: "erstattet" }, open: { tone: "neutral", label: "offen" }, overdue: { tone: "danger", label: "überfällig" } };

/** The marks the core gives a row of Dokumente (`marks::of_document`, `marks::of_state`, `marks::asks_how_paid`). */
export function withMarks<T extends { state: string; payment?: string | null }>(row: T) {
  const stateMark = STATE_MARKS[row.state] ?? { tone: "neutral", label: "läuft" };
  const filed = row.state === "filed";
  const paymentMark = filed && row.payment ? PAYMENT_MARKS[row.payment] : undefined;
  return { ...row, mark: paymentMark ?? stateMark, stateMark, asksHowPaid: filed && (row.payment === "open" || row.payment === "overdue") };
}

/** The mark the core gives an order (`marks::of_order`). */
/** How an account stands against its bank, as `marks::of_account` of the core says it. */
export function withAccountMark<T extends { findings: string[]; bankBalance: string | null; byHand: boolean }>(account: T) {
  const mark = account.findings.length > 0 ? { tone: "warn", label: "prüfen" } : account.byHand ? { tone: "neutral", label: "von Hand" } : account.bankBalance === null ? { tone: "neutral", label: "ohne Bank" } : { tone: "ok", label: "stimmt" };
  return { ...account, mark };
}

export function withOrderMark<T extends { invoice: number | null; noInvoice: boolean }>(order: T) {
  const lacksInvoice = order.invoice === null && !order.noInvoice;
  return { ...order, lacksInvoice, mark: lacksInvoice ? { tone: "danger", label: "fehlt" } : { tone: "ok", label: "vollständig" } };
}

export function withPayer<T extends { id: number }>(row: T) {
  const payer = paid.by[row.id];
  if (paid.outside.includes(row.id)) return { ...row, payment: "paid", paymentDay: MOCK_TODAY, paidOutside: true };
  return payer ? { ...row, payment: "paid", paymentDay: payer.day, paidBy: payer.name, ownShare: payer.share } : row;
}
// The transfers in the window of the invoice.
export const mockPayers = [
  {
    party: 21,
    name: "Erika Beispiel",
    transfers: [
      { booking: 31, day: "2026-03-10", amount: "200,00 €", purpose: "Urlaub Teil 1", ticked: true },
      { booking: 32, day: "2026-04-15", amount: "200,00 €", purpose: "Urlaub Teil 2", ticked: true },
      { booking: 33, day: "2026-06-28", amount: "199,50 €", purpose: "Urlaub Rest", ticked: true },
      { booking: 34, day: "2026-05-02", amount: "12,50 €", purpose: "Pizza", ticked: false },
    ],
  },
  { party: 22, name: "Jonas Muster", transfers: [] },
];

export const booking = ({ id, day, party, purpose, amount, incoming }: { id: number; day: string; party: string; purpose: string; amount: string; incoming: boolean }) => ({
  id, account: "Girokonto", day, party, otherSide: party, purpose, kind: incoming ? "Gutschrift" : "Lastschrift", incoming, amount, category: null, categoryByParty: false, documents: [], movement: null, statement: 3, page: 1,
});
export const bookings = [
  booking({ id: 1, day: "2026-03-28", party: "Beispiel Software GmbH", purpose: "Gehalt März", amount: "2.594,40 €", incoming: true }),
  booking({ id: 2, day: "2026-03-25", party: "Beispiel Markt", purpose: "Lebensmittel Filiale 12", amount: "34,12 €", incoming: false }),
  booking({ id: 3, day: "2026-03-21", party: "Beispiel Musik", purpose: "Abo März", amount: "11,99 €", incoming: false }),
  booking({ id: 4, day: "2026-03-03", party: "Wohnbau Musterstadt eG", purpose: "Miete März Wohnung 3", amount: "780,00 €", incoming: false }),
  booking({ id: 5, day: "2026-02-12", party: "Stadtwerke Musterstadt", purpose: "Abschlag Strom", amount: "85,00 €", incoming: false }),
  booking({ id: 6, day: "2026-02-03", party: "Beispiel Markt", purpose: "Lebensmittel Filiale 12", amount: "88,12 €", incoming: false }),
  // `&busy`: 400 bookings more in March 2026, for the measurement of a full month.
  ...Array.from({ length: new URLSearchParams(window.location.search).has("busy") ? 400 : 0 }, (_, at) => booking({ id: 2000 + at, day: `2026-03-${String(1 + (at % 28)).padStart(2, "0")}`, party: "Beispiel Kiosk", purpose: `Einkauf ${at + 1}`, amount: `${(2 + (at % 9)).toFixed(2).replace(".", ",")} €`, incoming: false })),
  // Older bookings, so a jump can lead beyond the first rows loaded.
  ...Array.from({ length: 300 }, (_, at) => {
    const day = new Date(Date.UTC(2026, 0, 31) - at * DAY_MS).toISOString().slice(0, 10);
    return booking({ id: 100 + at, day, party: "Beispiel Bäckerei", purpose: `Brot und Brötchen ${at + 1}`, amount: `${(3 + (at % 7)).toFixed(2).replace(".", ",")} €`, incoming: false });
  }),
];

// The CSV export of January 2026 behind document 7, newest first: the bakery's bookings of the month above (ids 100 to
// 130), a refund and a rent with a long purpose, each with the balance after it.
export const csvRows = (() => {
  const january = bookings.filter((row) => row.day.startsWith("2026-01"));
  const rows = [
    ...january.map((row) => ({ day: row.day, otherSide: row.party, kind: "Lastschrift", purpose: row.purpose, cents: -centsOf(row.amount), booking: row.id as number | null })),
    { day: "2026-01-15", otherSide: "Beispiel Versicherung AG", kind: "Gutschrift", purpose: "Erstattung Rechnung 2025-118", cents: 14_280, booking: null },
    { day: "2026-01-02", otherSide: "Wohnbau Musterstadt eG", kind: "Dauerauftrag", purpose: "Miete Januar Wohnung 3 Musterstraße 1 12345 Musterstadt Mietvertrag 0815-4711 Nebenkosten inklusive", cents: -78_000, booking: null },
  ].sort((a, b) => b.day.localeCompare(a.day));
  let balance = 225_755;
  return rows.map((row, at) => {
    const after = balance;
    balance -= row.cents;
    return { line: 10 + at, ...row, balance: after };
  });
})();
const csvDay = (iso: string) => iso.split("-").reverse().join(".");
export const csvAmount = (cents: number) => (cents / 100).toLocaleString("de-DE", { minimumFractionDigits: 2, maximumFractionDigits: 2 });
export const csvLines = [
  "Umsatzanzeige;Datei erstellt am: 01.02.2026 08:00",
  "",
  "IBAN;DE89 3704 0044 0532 0130 00",
  "Kontoname;Girokonto",
  "Bank;Beispielbank",
  "Zeitraum;01.01.2026 - 31.01.2026",
  "Saldo;2.257,55;EUR",
  "",
  "Buchung;Wertstellungsdatum;Auftraggeber/Empfänger;Buchungstext;Verwendungszweck;Referenz;Saldo;Währung;Betrag;Währung",
  ...csvRows.map((row) => [csvDay(row.day), csvDay(row.day), row.otherSide, row.kind, row.purpose, "", csvAmount(row.balance), "EUR", csvAmount(row.cents), "EUR"].join(";")),
];

export const orders = [
  { id: 1, shop: "Amazon", number: "123-1234567-1234567", day: "2026-03-01", total: "49,95 €", invoice: 1, invoiceName: "Rechnung Beispiel Musik 2026-03", noInvoice: false },
  { id: 2, shop: "Amazon", number: "123-7654321-7654321", day: "2026-02-14", total: "19,99 €", invoice: null, invoiceName: null, noInvoice: false },
  { id: 3, shop: "Amazon", number: "123-1111111-2222222", day: "2026-01-09", total: "12,49 €", invoice: null, invoiceName: null, noInvoice: true },
];
