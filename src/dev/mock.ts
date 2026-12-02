// A stand-in for the core in the dev server only, opened with `?mock` (http://localhost:1420/?mock): the commands
// answer with invented data, so a view can be seen in a browser without the Tauri window and without touching the
// owner's archive. Loaded by main.tsx in the dev build only, so it is in no release. Every name, amount and IBAN here
// is invented (knowledge/decision-public-repository.md).

type Args = Record<string, unknown> | undefined;

/** The invented today of the evaluations (#86) and its month: what lies after it has no bookings yet. */
const MOCK_TODAY = "2026-10-31";
const MOCK_MONTH = MOCK_TODAY.slice(0, 7);

/** An ISO day moved by days. */
function mockDay(day: string, by: number): string {
  return new Date(Date.parse(`${day}T00:00:00Z`) + by * 86400000).toISOString().slice(0, 10);
}

/** The months of `from` to `to` (#112) as the core takes them, a year by default, and the period before. */
function mockPeriod(args: Args) {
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
function mockWeeks(first: string, last: string): [string, string][] {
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

const page = (title: string, lines: string[]) =>
  `data:image/svg+xml;utf8,${encodeURIComponent(
    `<svg xmlns="http://www.w3.org/2000/svg" width="595" height="842" viewBox="0 0 595 842"><rect width="595" height="842" fill="#fff"/><text x="48" y="80" font-family="Segoe UI, sans-serif" font-size="22" font-weight="600">${title}</text>${lines
      .map((line, at) => `<text x="48" y="${140 + at * 26}" font-family="Segoe UI, sans-serif" font-size="13" fill="#333">${line}</text>`)
      .join("")}</svg>`,
  )}`;

const documents = [
  { id: 1, name: "Rechnung Beispiel Musik 2026-03", kind: "invoice", state: "filed", importedAt: new Date(Date.now() - 86400000).toISOString(), originalName: "rechnung-0815.pdf" },
  { id: 2, name: "Quittung Beispiel Markt 2026-03-11", kind: "receipt", state: "waiting", importedAt: "2026-03-11T17:20:00Z", originalName: "scan_0031.pdf", day: "2026-03-11" },
  { id: 3, name: "Kontoauszug Girokonto 2026-02", kind: "statement", state: "filed", importedAt: "2026-03-02T09:00:00Z", originalName: "auszug_02_2026.pdf", day: "2026-02-27" },
  { id: 4, name: "Rechnung Stadtwerke Musterstadt 2026-02", kind: "invoice", state: "filed", importedAt: "2026-02-20T10:00:00Z", originalName: "SW-2026-0413.pdf" },
  { id: 5, name: "Gehaltsabrechnung 2026-02", kind: "payslip", state: "open", importedAt: "2026-03-01T07:00:00Z", originalName: "lohn_02.pdf", day: "2026-02-01" },
  { id: 6, name: "Jahresauszug Depot 2025", kind: "statement", state: "filed", importedAt: "2026-01-10T09:00:00Z", originalName: "depot_2025.pdf", day: "2025-12-31" },
  // #102: a statement exported as CSV, shown as a table in place of a page.
  { id: 7, name: "Kontoauszug Girokonto 2026-01", kind: "statement", state: "filed", importedAt: "2026-02-01T08:00:00Z", originalName: "umsaetze_girokonto.csv", day: "2026-01-30" },
  // #166: an invoice a friend paid, and the owner transferred her about half of it in three parts.
  { id: 8, name: "Rechnung Beispiel Reisen 2026-03", kind: "invoice", state: "filed", importedAt: "2026-03-03T09:00:00Z", originalName: "reise-2026-118.pdf", day: "2026-03-02" },
  // `&rows=5000`: as many invented documents more, for the measurement of #60.
  ...Array.from({ length: Number(new URLSearchParams(window.location.search).get("rows") ?? 0) }, (_, at) => ({ id: 1000 + at, name: `Rechnung Beispiel Handel ${String(at + 1).padStart(4, "0")}`, kind: "invoice", state: "filed", importedAt: new Date(Date.UTC(2025, 0, 1) - at * 3600000).toISOString(), originalName: `rechnung-${at + 1}.pdf` })),
].map((row) => ({ ...row, fileType: row.id === 7 ? "csv" : "pdf", pages: row.id === 6 ? 32 : row.id === 7 ? 1 : row.kind === "statement" ? 3 : 1, textState: row.id === 7 ? "table" : "text", nameByOwner: false, arrival: null, paired: null, ...payment(row.id) }));

// #63: document 1 is paid, 4 is overdue. #166: document 8 was paid by another person, until "Rückgängig".
let mockPaidBy: Record<number, { name: string; share: string; day: string }> = { 8: { name: "Erika Beispiel", share: "599,50 €", day: "2026-06-28" } };
// #167: the invoices the owner said an account without statements paid, none at the start.
let mockOutside: number[] = [];
function payment(id: number) {
  const none = { paidBy: null, ownShare: null, paidOutside: false };
  return id === 1 ? { payment: "paid", paymentDay: "2026-03-05", ...none } : id === 4 ? { payment: "overdue", paymentDay: "2026-03-06", ...none } : id === 8 ? { payment: "overdue", paymentDay: "2026-03-16", ...none } : { payment: null, paymentDay: null, ...none };
}
/** The row of a document with who paid it for the owner, as the core would say it now. */
function withPayer<T extends { id: number }>(row: T) {
  const payer = mockPaidBy[row.id];
  if (mockOutside.includes(row.id)) return { ...row, payment: "paid", paymentDay: MOCK_TODAY, paidOutside: true };
  return payer ? { ...row, payment: "paid", paymentDay: payer.day, paidBy: payer.name, ownShare: payer.share } : row;
}
// The invented persons the owner transferred money to, with the transfers in the window of the invoice.
const mockPayers = [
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

const booking = (id: number, day: string, party: string, purpose: string, amount: string, incoming: boolean) => ({
  id, account: "Girokonto", day, party, otherSide: party, purpose, kind: incoming ? "Gutschrift" : "Lastschrift", incoming, amount, category: null, categoryByParty: false, documents: [], movement: null, statement: 3, page: 1,
});
const bookings = [
  booking(1, "2026-03-28", "Beispiel Software GmbH", "Gehalt März", "2.594,40 €", true),
  booking(2, "2026-03-25", "Beispiel Markt", "Lebensmittel Filiale 12", "34,12 €", false),
  booking(3, "2026-03-21", "Beispiel Musik", "Abo März", "11,99 €", false),
  booking(4, "2026-03-03", "Wohnbau Musterstadt eG", "Miete März Wohnung 3", "780,00 €", false),
  booking(5, "2026-02-12", "Stadtwerke Musterstadt", "Abschlag Strom", "85,00 €", false),
  booking(6, "2026-02-03", "Beispiel Markt", "Lebensmittel Filiale 12", "88,12 €", false),
  // `&busy`: 400 bookings more in March 2026, for the measurement of a full month of #87.
  ...Array.from({ length: new URLSearchParams(window.location.search).has("busy") ? 400 : 0 }, (_, at) => booking(2000 + at, `2026-03-${String(1 + (at % 28)).padStart(2, "0")}`, "Beispiel Kiosk", `Einkauf ${at + 1}`, `${(2 + (at % 9)).toFixed(2).replace(".", ",")} €`, false)),
  // Older bookings, so a jump can lead beyond the first rows loaded (#58).
  ...Array.from({ length: 300 }, (_, at) => {
    const day = new Date(Date.UTC(2026, 0, 31) - at * 86400000).toISOString().slice(0, 10);
    return booking(100 + at, day, "Beispiel Bäckerei", `Brot und Brötchen ${at + 1}`, `${(3 + (at % 7)).toFixed(2).replace(".", ",")} €`, false);
  }),
];

// #102: the CSV export of January 2026 behind document 7, newest first: the bakery's bookings of the month above (ids 100
// to 130), a refund and a rent with a long purpose, each with the balance after it. Invented as everything here.
const csvRows = (() => {
  const january = bookings.filter((row) => row.day.startsWith("2026-01"));
  const cents = (amount: string) => Math.round(Number(amount.replace(/[^0-9,]/g, "").replace(",", ".")) * 100);
  const rows = [
    ...january.map((row) => ({ day: row.day, otherSide: row.party, kind: "Lastschrift", purpose: row.purpose, cents: -cents(row.amount), booking: row.id as number | null })),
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
const csvAmount = (cents: number) => (cents / 100).toLocaleString("de-DE", { minimumFractionDigits: 2, maximumFractionDigits: 2 });
const csvLines = [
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

const orders = [
  { id: 1, shop: "Amazon", number: "123-1234567-1234567", day: "2026-03-01", total: "49,95 €", invoice: 1, invoiceName: "Rechnung Beispiel Musik 2026-03", noInvoice: false },
  { id: 2, shop: "Amazon", number: "123-7654321-7654321", day: "2026-02-14", total: "19,99 €", invoice: null, invoiceName: null, noInvoice: false },
  { id: 3, shop: "Amazon", number: "123-1111111-2222222", day: "2026-01-09", total: "12,49 €", invoice: null, invoiceName: null, noInvoice: true },
];

const answers: Record<string, (args: Args) => unknown> = {
  app_status: () => ({ version: "0.0.0-dev", archive: { state: "ready" } }),
  review_groups: () => [{ key: "check:agree", label: "Werte stimmen nicht überein", count: 1 }, { key: "check:kind", label: "Art unklar", count: 1 }, ...(mockPaidBy[4] ? [] : [{ key: "link:paid-by", label: "Von jemand anderem bezahlt?", count: 1 }])],
  review_questions: (args) =>
    args?.key === "link:paid-by"
      ? mockPaidBy[4]
        ? []
        : [{ document: 4, key: "link:paid-by", name: "Rechnung Stadtwerke Musterstadt 2026-02", field: "transfer", text: "Hat Erika Beispiel diese Rechnung bezahlt?", page: 1, pages: 1, mail: false, readings: mockPayers[0]?.transfers.map((one) => ({ reader: "Erika Beispiel", printed: one.purpose, shown: `${one.day.split("-").reverse().join(".")} · ${one.amount} · ${one.purpose}`, page: null, mark: null })) ?? [] }]
      : args?.key === "check:kind"
      ? [{ document: 5, key: "check:kind", name: "Gehaltsabrechnung 2026-02", text: "Was ist das für ein Dokument?", page: 1, pages: 1, readings: [] }]
      : [{ document: 2, key: "check:agree", name: "Quittung Beispiel Markt 2026-03-11", text: "Ist das Brutto 34,12 €?", page: 1, pages: 2, readings: [{ reader: "Code", printed: "34,12", shown: "34,12 €", page: 1, mark: [0.08, 0.46, 0.5, 0.03] }, { reader: "Modell", printed: "34,21", shown: "34,21 €", page: 2, mark: [0.08, 0.2, 0.5, 0.03] }] }],
  intake_overview: () => ({ paused: false, open: 2, running: [{ id: 9, name: "Rechnung_Nov.pdf", stage: "text", error: null }, { id: 10, name: "Scan_0032.pdf", stage: "queued", error: null }], failed: [], addedToday: 3, pdfMissing: null, waitingForModel: 0 }),
  list_documents: () => documents.map(withPayer),
  // #166: the dialog "Von jemand anderem bezahlt …", its decision and "Rückgängig".
  paid_by_offer: () => ({ gross: "1.200,00 €", persons: mockPayers, suggested: 21 }),
  mark_paid_by: (args) => {
    const person = mockPayers.find((one) => one.party === args?.party);
    const ticked = (person?.transfers ?? []).filter((one) => (args?.bookings as number[] | undefined)?.includes(one.booking));
    const cents = ticked.reduce((sum, one) => sum + Math.round(Number(one.amount.replace(" €", "").replace(/\./g, "").replace(",", ".")) * 100), 0);
    mockPaidBy = { ...mockPaidBy, [Number(args?.document)]: { name: person?.name ?? "", share: `${(cents / 100).toLocaleString("de-DE", { minimumFractionDigits: 2 })} €`, day: ticked.map((one) => one.day).sort().at(-1) ?? MOCK_TODAY } };
    return null;
  },
  mark_paid_outside: (args) => {
    mockOutside = [...mockOutside, Number(args?.document)];
    return null;
  },
  undo_paid_outside: (args) => {
    mockOutside = mockOutside.filter((id) => id !== Number(args?.document));
    return null;
  },
  undo_paid_by: (args) => {
    mockPaidBy = Object.fromEntries(Object.entries(mockPaidBy).filter(([id]) => Number(id) !== args?.document));
    return null;
  },
  quick_search: (args) => {
    const text = String(args?.text ?? "").toLowerCase();
    const hit = (value: string) => value.toLowerCase().includes(text);
    const parties = [...new Set(bookings.map((row) => row.party))].filter(hit);
    return {
      documents: documents.filter((row) => hit(row.name)).slice(0, 20).map((row) => ({ id: row.id, name: row.name, detail: null })),
      accounts: hit("Girokonto") ? [{ id: 1, name: "Girokonto", detail: "DE89370400440532013000" }] : [],
      parties: parties.slice(0, 20).map((name, at) => ({ id: at + 1, name, detail: `${bookings.filter((row) => row.party === name).length} Buchungen` })),
      bookings: bookings.filter((row) => hit(`${row.party} ${row.purpose} ${row.amount}`)).slice(0, 20).map((row) => ({ id: row.id, name: row.party, detail: `${row.day.split("-").reverse().join(".")} · ${row.incoming ? "+" : "-"}${row.amount}` })),
    };
  },
  overdue_invoices: () => documents.map(withPayer).filter((row) => row.payment === "overdue").length,
  set_needs_no_document: (args) => answers.booking_detail?.(args),
  reveal_log: () => null,
  open_document: () => null,
  delete_documents: () => null,
  search_documents: (args) => {
    const text = String(args?.text ?? "").toLowerCase();
    const named = documents.filter((row) => row.name.toLowerCase().includes(text)).map((row) => ({ document: row.id, page: null, line: null }));
    const lines = "gitarrensaiten".includes(text) || text.startsWith("gitarre") ? [{ document: 1, page: 1, line: "Pos. 1  Gitarrensaiten          10,00 €" }] : [];
    return [...named, ...lines.filter((hit) => !named.some((one) => one.document === hit.document))];
  },
  document_fields: () => [{ field: "sender", name: "Absender" }, { field: "invoice_date", name: "Datum" }, { field: "due_date", name: "Fällig" }, { field: "net", name: "Netto" }, { field: "gross", name: "Brutto" }],
  correct_value: (args) => {
    if (args?.field === "gross" && !/^[0-9.]+(,[0-9]{2})? ?€?$/.test(String(args?.text ?? "").trim())) throw { kind: "refused", message: "„" + String(args?.text) + "“ ist kein Betrag." };
    return { values: [{ field: String(args?.field), name: "Brutto", value: String(args?.text), amount: true, source: "owner" }], paidBy: [] };
  },
  undo_correction: () => ({ values: [{ field: "gross", name: "Brutto", value: "119,00 €", amount: true, source: "read" }], paidBy: [] }),
  change_kind: (args) => {
    if (args?.document === 3) throw { kind: "refused", message: "Ein Kontoauszug mit Buchungen behält seine Art. Lösche ihn mit „Löschen …“." };
    return null;
  },
  document_question: (args) => (args?.document === 2 ? "check:agree" : null),
  filed_summary: () => ({ filed: documents.filter((row) => row.state === "filed").length, recent: documents.filter((row) => row.state === "filed").slice(0, 2).map((row) => ({ id: row.id, name: row.name })) }),
  page_image: (args) => {
    const row = documents.find((document) => document.id === args?.document);
    return page(`${row?.name ?? "Dokument"} · Seite ${String(args?.page ?? 1)}`, ["Beispiel GmbH · Musterstraße 1 · 12345 Musterstadt", "", "Pos. 1  Gitarrensaiten          10,00 €", "Pos. 2  Versand                 0,00 €", "", "Netto                           100,00 €", "Umsatzsteuer 19 %                19,00 €", "Brutto                          119,00 €"]);
  },
  statement_table: (args) => {
    if (args?.document !== 7) throw { kind: "notFound", message: "Das Dokument oder die Seite gibt es nicht." };
    return { name: "Girokonto", iban: "DE89 3704 0044 0532 0130 00", bank: "Beispielbank", from: "2026-01-01", to: "2026-01-31", closing: 225_755, rows: csvRows };
  },
  document_detail: (args) => ({
    values:
      args?.document === 3 || args?.document === 7
        ? []
        : [
            // #94: a sender the owner gave, without a page, and a long number, as the owner's archive had them.
            { field: "sender", name: "Absender", value: "Beispiel Musikhaus Notenblatt und Saiten GmbH", amount: false, source: "owner", reader: "Du", page: null, mark: null },
            { field: "order_number", name: "Bestellung", value: "428-5550193-2207164-BEISPIEL", amount: false, source: "read", reader: "Code", page: 1, mark: [0.08, 0.2, 0.4, 0.025] },
            { field: "invoice_date", name: "Datum", value: "02.03.2026", amount: false, source: "read", reader: "Modell", page: 1, mark: null },
            { field: "net", name: "Netto", value: "100,00 €", amount: true, source: "sender", reader: "E-Rechnung", page: null, mark: null },
            { field: "gross", name: "Brutto", value: "119,00 €", amount: true, source: "checked", reader: "Code", page: 1, mark: [0.08, 0.43, 0.6, 0.025] },
          ],
    paidBy: args?.document === 1 ? [{ booking: 7, account: 1, accountName: "Girokonto", day: "2026-03-05", amount: "119,00 €", incoming: false }] : [],
    payer: mockPaidBy[Number(args?.document)] ? { party: 21, name: mockPaidBy[Number(args?.document)]?.name ?? "", share: mockPaidBy[Number(args?.document)]?.share ?? "", why: "Du hast es am 02.12.2026 so entschieden." } : null,
    outside: mockOutside.includes(Number(args?.document)) ? { amount: "119,00 €", why: "Du hast es am 02.12.2026 so entschieden." } : null,
  }),
  // #88: the documents that came in per month, the sender of a document and the text of a page, invented.
  documents_by_month: () =>
    ["2025-11", "2025-12", "2026-01", "2026-02", "2026-03"].map((month, at) => ({ month, kinds: ["invoice", "receipt", "statement", "payslip", "other"].map((kind, k) => ({ kind, count: (at * 3 + k * 2) % 7 })) })),
  sender_documents: (args) =>
    args?.document === 1 || args?.document === 4
      ? {
          party: 11,
          name: args?.document === 1 ? "Beispiel Musik" : "Stadtwerke Musterstadt",
          statement: null,
          documents: Array.from({ length: 12 }, (_, at) => ({ id: at === 0 ? Number(args?.document) : 500 + at, name: `Rechnung ${at === 0 ? "aktuell" : 12 - at}`, kind: "invoice", day: `20${at > 2 ? 25 : 26}-${String(((14 - at) % 12) + 1).padStart(2, "0")}-02`, number: `R-${2026 - (at > 2 ? 1 : 0)}-${String(at + 1).padStart(3, "0")}`, cents: 8500 + (at % 3) * 200, amount: `${(85 + (at % 3) * 2).toFixed(2).replace(".", ",")} €`, paid: at === 0 ? null : `20${at > 2 ? 25 : 26}-${String(((14 - at) % 12) + 1).padStart(2, "0")}-06` })),
        }
      : args?.document === 3 || args?.document === 6
        ? { party: null, name: null, documents: [], statement: { account: 1, accountName: "Girokonto", from: "2026-02-01", to: "2026-02-28", opening: "2.257,55 €", closing: "2.345,67 €", matches: true } }
        : args?.document === 7
          ? { party: null, name: null, documents: [], statement: { account: 1, accountName: "Girokonto", from: "2026-01-01", to: "2026-01-31", opening: `${csvAmount((csvRows.at(-1)?.balance ?? 0) - (csvRows.at(-1)?.cents ?? 0))} €`, closing: "2.257,55 €", matches: true } }
        : { party: null, name: null, documents: [], statement: null },
  page_text: (args) =>
    args?.document === 7
      ? csvLines.map((text, at) => ({ line: at + 1, text, value: null, field: null }))
      : Number(args?.page ?? 1) > 1
      ? []
      : ["Beispiel GmbH · Musterstraße 1 · 12345 Musterstadt", "Rechnung RE-2026-0315", "Datum 02.03.2026", "Pos. 1  Gitarrensaiten          10,00 €", "Netto                           100,00 €", "Umsatzsteuer 19 %                19,00 €", "Brutto                          119,00 €"].map((text, at) => ({ line: at + 1, text, value: at === 6 ? "Bruttobetrag" : at === 0 ? "Absender" : null, field: at === 6 ? "gross" : at === 0 ? "sender" : null })),
  document_checks: (args) => ({ state: args?.document === 2 ? "waiting" : "filed", rule: "file.checks:1", decidedAt: "2026-03-04T08:01:00Z", checks: [{ check: "check:sum", field: "gross", passed: true, detail: "Netto und Umsatzsteuer ergeben das Brutto." }] }),
  list_orders: () => orders,
  order_invoice_candidates: () => [{ document: 4, name: "Rechnung Stadtwerke Musterstadt 2026-02", gross: "85,00 €", day: "2026-02-18" }],
  list_accounts: () => [
    { id: 1, name: "Girokonto", iban: "DE89370400440532013000", balance: "2.345,67 €", bankBalance: "2.345,67 €", bankDay: "2026-02-28", findings: ["Am 31.03.2026 zeigt die Bank 2.346,67 €, das Archiv zählt 2.345,67 €."], missingStatement: false, byHand: false, openingFree: false, kind: "giro", expects: "statements", depot: null },
    { id: 2, name: "Tagesgeld", iban: "GB82WEST12345698765432", balance: "5.120,00 €", bankBalance: "5.120,00 €", bankDay: "2026-06-30", findings: ["Zwischen dem 30.06.2026 und dem 01.10.2026 fehlt ein Kontoauszug."], missingStatement: true, byHand: false, openingFree: false, kind: "savings", expects: "statements", depot: null },
    { id: 3, name: "Kreditkarte", iban: "DE00120300000000202051", balance: "-312,40 €", bankBalance: "-312,40 €", bankDay: "2026-10-31", findings: [], missingStatement: false, byHand: false, openingFree: false, kind: "card", expects: "statements", depot: null },
    { id: 4, name: "Bargeld", iban: null, balance: "200,00 €", bankBalance: null, bankDay: null, findings: [], missingStatement: false, byHand: true, openingFree: true, kind: "cash", expects: "none", depot: null },
    // #159: cooperative shares with one yearly statement and no rhythm, so no month is missing and Start has no step.
    { id: 5, name: "Geschäftsanteile", iban: "DE00500105170000000042", balance: "160,00 €", bankBalance: "160,00 €", bankDay: "2025-12-31", findings: [], missingStatement: false, byHand: false, openingFree: false, kind: "shares", expects: "none", depot: null },
    // #160: a fund depot kept by hand, 12 rates of 150,00 € paid in and a value the owner entered.
    { id: 6, name: "Fondsdepot", iban: null, balance: "1.914,30 €", bankBalance: null, bankDay: null, findings: [], missingStatement: false, byHand: true, openingFree: true, kind: "depot", expects: "none", depot: { paidIn: "1.800,00 €", value: "1.914,30 €", valueDay: "2026-10-31", valueCents: 191430 } },
  ],
  list_bookings: (args) => {
    const filter = (args?.filter ?? {}) as { offset?: number; limit?: number; around?: number | null; text?: string | null; bookings?: number[] | null };
    const named = filter.bookings ? bookings.filter((row) => filter.bookings?.includes(row.id)) : bookings;
    const found = filter.text ? named.filter((row) => `${row.party} ${row.purpose}`.toLowerCase().includes(String(filter.text).toLowerCase())) : named;
    const at = filter.around == null ? -1 : found.findIndex((row) => row.id === filter.around);
    const missing = filter.around != null && at < 0;
    const offset = at >= 0 ? Math.max(0, at - 20) : missing ? 0 : (filter.offset ?? 0);
    return { rows: found.slice(offset, offset + (filter.limit ?? 200)), offset, missing, total: found.length, income: "2.594,40 €", spending: "999,23 €" };
  },
  // #87: the months of "Umsätze", from the same invented bookings, under the text and the jump of the list.
  list_booking_months: (args) => {
    const filter = (args?.filter ?? {}) as { text?: string | null; around?: number | null; bookings?: number[] | null };
    const cents = (amount: string) => Math.round(Number(amount.replace(" €", "").replace(/\./g, "").replace(",", ".")) * 100);
    const named = filter.bookings ? bookings.filter((row) => filter.bookings?.includes(row.id)) : bookings;
    const found = filter.text ? named.filter((row) => `${row.party} ${row.purpose}`.toLowerCase().includes(String(filter.text).toLowerCase())) : named;
    const all = [...new Set(found.map((row) => row.day.slice(0, 7)))].sort().reverse();
    const jumpedTo = filter.around == null ? null : (bookings.find((row) => row.id === filter.around)?.day.slice(0, 7) ?? null);
    const anchor = jumpedTo ?? (args?.anchor as string | null) ?? null;
    const shown = all.filter((month) => anchor === null || month <= anchor).slice(0, Number(args?.count ?? 3));
    const names = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];
    const euro = (value: number) => `${Math.floor(Math.abs(value) / 100).toLocaleString("de-DE")},${String(Math.abs(value) % 100).padStart(2, "0")} €`;
    const months = shown.map((month) => {
      const rows = found.filter((row) => row.day.startsWith(month));
      const income = rows.filter((row) => row.incoming).reduce((sum, row) => sum + cents(row.amount), 0);
      const spending = rows.filter((row) => !row.incoming).reduce((sum, row) => sum + cents(row.amount), 0);
      const byParty = new Map<string, number>();
      for (const row of rows.filter((one) => !one.incoming)) byParty.set(row.purpose.includes("Miete") ? "Miete und Wohnen" : row.purpose.includes("Brot") ? "Lebensmittel" : "Ohne Kategorie", (byParty.get(row.purpose.includes("Miete") ? "Miete und Wohnen" : row.purpose.includes("Brot") ? "Lebensmittel" : "Ohne Kategorie") ?? 0) + cents(row.amount));
      return { month, title: `${names[Number(month.slice(5, 7)) - 1]} ${month.slice(0, 4)}`, count: rows.length, income, spending, incomeText: `+${euro(income)}`, spendingText: euro(spending), leftText: `${income >= spending ? "+" : "-"}${euro(income - spending)}`, shares: [...byParty].sort((a, b) => b[1] - a[1]).map(([name, sum], at) => ({ id: at + 1, name, cents: sum })), rows };
    });
    const days = [...new Set(months.flatMap((month) => month.rows.map((row) => row.day)))].sort().map((day) => {
      const rows = found.filter((row) => row.day === day);
      return { day, income: rows.filter((row) => row.incoming).reduce((sum, row) => sum + cents(row.amount), 0), spending: rows.filter((row) => !row.incoming).reduce((sum, row) => sum + cents(row.amount), 0) };
    });
    const first = shown[0];
    const last = shown.at(-1);
    return { months, days, newer: first ? (all.filter((month) => month > first).at(-1) ?? null) : null, older: last ? (all.find((month) => month < last) ?? null) : null, total: found.length, monthsWithHits: all.length };
  },
  recheck_folders: () => answers.list_folders?.({}),
  // #71: both switches off at the start.
  background_settings: () => ({ startWithComputer: false, keepRunning: false }),
  set_start_with_computer: () => null,
  set_keep_running: () => null,
  // #68: an account without statements, its opening and its bookings by hand.
  create_hand_account: () => 5,
  set_opening_balance: () => null,
  add_hand_booking: () => 900,
  change_hand_booking: () => 1,
  remove_hand_booking: () => 1,
  undo_hand_change: () => null,
  move_to_hand_account: () => 1,
  booking_detail: (args) => {
    const row = bookings.find((booking) => booking.id === args?.booking) ?? bookings[0];
    // The bookings of January come from the CSV export of #102, the others from the PDF of February.
    const statement = row?.day.startsWith("2026-01") ? { document: 7, name: "Kontoauszug Girokonto 2026-01", page: 1, fileType: "csv" } : { document: 3, name: "Kontoauszug Girokonto 2026-02", page: 1, fileType: "pdf" };
    return { ...row, byHand: false, cents: 0, category: null, valueDay: null, candidates: [], partyYear: { party: row?.party ?? "", year: 2026, count: 3, sum: row?.amount ?? "", incoming: row?.incoming ?? false, latest: [] }, counterpart: null, statement, needsNoDocument: false, partyNeedsNoDocument: false };
  },
  // #73: document 1 and booking 3 are the invoice paid through PayPal of the showcase, everything else stands alone.
  joined_of: (args) => {
    const card = (key: string, kind: string, name: string, day: string | null = null, amount: string | null = null, ids: Record<string, number> = {}) => ({ key, kind, name, day, amount, document: null, booking: null, account: null, party: null, ...ids });
    const line = (from: string, to: string, why: string, undoLink: number | null = null) => ({ from, to, why, undoLink, undoMove: null });
    if (args?.document !== 1 && args?.booking !== 3) {
      const document = documents.find((row) => row.id === args?.document);
      const alone = bookings.find((row) => row.id === args?.booking);
      return { cards: [document ? card(`document:${document.id}`, "Dokument", document.name, null, null, { document: document.id }) : card(`booking:${alone?.id ?? 0}`, "Buchung", alone?.party ?? "Buchung", alone?.day ?? null, alone?.amount ?? null, { booking: alone?.id ?? 0 })], lines: [] };
    }
    const cards = [
      card("document:1", "Rechnung", "Rechnung Beispiel Musik 2026-03", "2026-03-02", "119,00 €", { document: 1 }),
      card("booking:3", "Buchung", "Beispiel Musik · Abo März", "2026-03-21", "-11,99 €", { booking: 3 }),
      card("document:2", "Zahlungsbeleg", "PayPal Beispiel Musik", "2026-03-04", "119,00 €", { document: 2 }),
      card("order:1", "Bestellung", "Amazon 123-1234567-1234567", "2026-03-01", "49,95 €"),
      card("party:11", "Partner", "Beispiel Musik", null, null, { party: 11 }),
      card("document:3", "Kontoauszug", "Kontoauszug Girokonto 2026-02", "2026-03-02", null, { document: 3 }),
      card("account:1", "Konto", "Girokonto", null, null, { account: 1 }),
    ];
    const first = args?.booking === 3 ? 1 : 0;
    return {
      cards: [cards[first], ...cards.filter((_, at) => at !== first)],
      lines: [
        line("document:1", "booking:3", "Die Buchung des Zahlungsbelegs gehört auch zu seiner Rechnung.", 11),
        line("document:1", "document:2", "Gleicher Betrag, Datum binnen 10 Tagen, und der Name des Verkäufers oder die Bestellnummer."),
        line("document:1", "order:1", "Die Bestellnummer steht in der Rechnung."),
        line("document:1", "party:11", "Der Partner der Buchung oder der Absender des Dokuments."),
        line("booking:3", "document:3", "Die Buchung steht in diesem Kontoauszug."),
        line("booking:3", "account:1", "Die Buchung ist auf diesem Konto."),
      ],
    };
  },
  undo_link: () => null,
  undo_move: () => null,
  balances_by_month: () => ({ accounts: [], total: ["2026-01-31", "2026-02-28", "2026-03-31", "2026-04-30", "2026-05-31", "2026-06-30", "2026-07-31", "2026-08-31", "2026-09-30", "2026-10-31"].map((day, at) => ({ day, cents: 412300 + at * 91000, text: `${(4123 + at * 910).toLocaleString("de-DE")},00 €`, byBank: false, differenceText: null })) }),
  evaluation_years: () => [2026, 2025, 2024, 2023, 2022],
  // #86, #112: the steps of a period of months, invented: a year or any months up to an invented today, the 31 October
  // 2026; a month after it has no bookings yet. The same month of each year gives the same amounts.
  evaluation_steps: (args) => {
    const period = mockPeriod(args);
    const { keys, first, lastDay } = period;
    const last = keys.filter((key) => key <= MOCK_MONTH).length - 1;
    const names = ["Miete und Wohnen", "Lebensmittel", "Auto und Tanken", "Versicherungen", "Restaurant und Café"];
    const base = [78000, 33000, 18000, 10000, 9000, 6000];
    const ofYear = (at: number) => Number(keys[at]?.slice(5, 7) ?? 1) - 1;
    const wave = (at: number, row: number) => (at > last ? 0 : Math.round(base[row]! * (1 + (((ofYear(at) * 7 + row * 3) % 9) - 4) / 14)));
    const months = keys.map((_, at) => base.map((_, row) => wave(at, row)));
    const weeks = mockWeeks(first, lastDay).map(([from, to], at) => {
      const month = keys.indexOf(from.slice(0, 7));
      return { from, to, parts: base.map((_, row) => (month > last ? 0 : Math.round(wave(month, row) / 4.3 + ((at * 13 + row * 5) % 7) * 300 - (row === 0 ? (at % 4 === 0 ? -50000 : 19000) : 0)))).map((cents) => Math.max(0, cents)), income: month > last ? 0 : at % 4 === 3 ? 259440 : 0 };
    });
    const grid = [...names, "Freizeit", "Gesundheit", null].map((name, row) => ({ id: name ? row + 1 : null, name, months: keys.map((_, at) => (row < 5 ? wave(at, row) : at > last ? 0 : 1500 + ((ofYear(at) * 11 + row * 7) % 9) * 900)), before: (row < 5 ? base[row]! : 9000) * (last + 1) * (row % 2 ? 0.92 : 1.07) }));
    const total = (rows: number[]) => rows.reduce((a, b) => a + b, 0);
    const spent = grid.map((row) => total(row.months));
    const income = 259440 * (last + 1) + (keys.slice(0, last + 1).includes(`${first.slice(0, 4)}-05`) ? 19460 : 0);
    const fig = (now: number, before: number) => ({ now: Math.round(now), before: Math.round(before), text: `${(now / 100).toFixed(2).replace(".", ",")} €` });
    const start = 412300;
    const end = start + income - total(spent) - 50000;
    const to = lastDay < MOCK_TODAY ? lastDay : MOCK_TODAY;
    const year = Number(lastDay.slice(0, 4));
    return {
      first,
      last: lastDay,
      groups: [...names.map((name, at) => ({ id: at + 1, name, rest: false })), { id: null, name: "Übrige", rest: true }],
      months,
      monthIncome: keys.map((key, at) => (at > last ? 0 : 259440 + (key.endsWith("-05") ? 19460 : 0))),
      weeks,
      grid,
      bridge: { startDay: mockDay(first, -1), start, steps: [{ name: "Einnahmen", cents: income, kind: "income", category: null }, ...grid.map((row, at) => ({ name: row.name ?? "Ohne Kategorie", cents: -spent[at]!, kind: "spending", category: row.id })), { name: "Umbuchungen", cents: -50000, kind: "moves", category: null }], endDay: to, end },
      figures: { to, beforeFrom: period.beforeFirst, beforeTo: period.beforeEnd(to), income: fig(income, income * 0.93), spending: fig(total(spent), total(spent) * 0.97), left: fig(income - total(spent), (income - total(spent)) * 0.85), balance: fig(end, end * 0.8), fixed: fig(98000 * (last + 1), 95000 * (last + 1)), withoutDocument: fig(41260, 52800) },
      years: Array.from({ length: 5 }, (_, at) => ({ year: year - at, income: income - at * 120000, spending: total(spent) - at * 90000, months: Array.from({ length: 12 }, (_, month) => base.map((cents, row) => Math.round(cents * (1 + (((month * 7 + row * 3) % 9) - 4) / 14) * (1 - at * 0.05)))), categories: [...spent.map((cents) => Math.round(cents * (1 - at * 0.06))), 0] })),
    };
  },
  // #89: the days around an invented today, the 31 October 2026: booked back to the last statement, the 28 October,
  // and expected after it (#172): the recurring runs, a bill in its window, a usual week and the span around them.
  start_days: (args) => {
    const back = Number(args?.back ?? 7);
    const ahead = Number(args?.ahead ?? 16);
    const today = Date.UTC(2026, 9, 31);
    const iso = (at: number) => new Date(today + at * 86400000).toISOString().slice(0, 10);
    const euro = (value: number) => `${value < 0 ? "-" : ""}${Math.floor(Math.abs(value) / 100).toLocaleString("de-DE")},${String(Math.abs(value) % 100).padStart(2, "0")} €`;
    let balance = 412300;
    // The last statement ends three days before today.
    const KNOWN = -3;
    const booked = Array.from({ length: back + 1 }, (_, index) => {
      const at = index - back;
      const day = iso(at);
      const dom = Number(day.slice(8, 10));
      const rows: { booking: number; name: string; cents: number; text: string; recurring: boolean }[] = [];
      if (dom === 28) rows.push({ booking: 2000 + index, name: "Beispiel Software GmbH", cents: 259440, text: "+2.594,40 €", recurring: true });
      if (dom === 3) rows.push({ booking: 3000 + index, name: "Wohnbau Musterstadt eG", cents: -78000, text: "-780,00 €", recurring: true });
      if (dom === 21) rows.push({ booking: 4000 + index, name: "Beispiel Musik", cents: -1199, text: "-11,99 €", recurring: true });
      const small = at % 3 === 0 ? 2400 + (Math.abs(at) % 7) * 310 : 0;
      if (at <= KNOWN) balance += rows.reduce((sum, row) => sum + row.cents, 0) - small;
      // `&busy`: 60 documents more came in today, as after a large import, for the crowded day of #95.
      const many = at === 0 && new URLSearchParams(window.location.search).has("busy") ? Array.from({ length: 60 }, (_, n) => ({ document: 5000 + n, name: `Beispiel Dokument ${n + 1}`, state: n % 4 === 0 ? "waiting" : "filed", line: n % 4 === 0 ? "wartet auf Prüfung" : "abgelegt" })) : [];
      const documents = at === -2 ? [{ document: 1, name: "Rechnung Beispiel Musik 2026-03", state: "filed", line: "abgelegt, bezahlt am 05.03.2026" }] : at === 0 ? [{ document: 2, name: "Quittung Beispiel Markt", state: "waiting", line: "wartet auf Prüfung" }, ...many] : [];
      return { day, balance, booked: at <= KNOWN ? rows : [], documents, spending: at <= KNOWN ? [rows.some((row) => row.cents === -78000) ? 78000 : 0, small, 0, 0, 0, rows.some((row) => row.cents === -1199) ? 1199 : 0] : [0, 0, 0, 0, 0, 0] };
    });
    // What is expected after the last statement: each payment on its likeliest day, and in the span at the worst and
    // the best day of its window with the smallest and the largest of its amounts.
    const span = { low: new Map<string, number>(), high: new Map<string, number>() };
    const count = (map: Map<string, number>, day: string, cents: number) => map.set(day, (map.get(day) ?? 0) + cents);
    const paymentDays = Array.from({ length: ahead - KNOWN }, (_, index) => {
      const at = KNOWN + 1 + index;
      const day = iso(at);
      const dom = Number(day.slice(8, 10));
      const exact = { earliest: day, latest: day, exact: true, about: false, least: null, most: null };
      const payments = [
        ...(dom === 28 ? [{ party: 1, name: "Beispiel Software GmbH", cents: 259440, text: "+2.594,40 €", incoming: true, ...exact }] : []),
        ...(dom === 3 ? [{ party: 12, name: "Wohnbau Musterstadt eG", cents: -78000, text: "-780,00 €", incoming: false, ...exact }] : []),
        ...(dom === 21 ? [{ party: 11, name: "Beispiel Musik", cents: -1199, text: "-11,99 €", incoming: false, ...exact }] : []),
        ...(dom === 10 ? [{ party: 14, name: "Stadtwerke Musterstadt", cents: -8500, text: "-85,00 €", incoming: false, earliest: iso(at - 3), latest: iso(at + 4), exact: false, about: true, least: -9100, most: -7900 }] : []),
      ];
      for (const one of payments) {
        count(span.low, one.incoming ? one.latest : one.earliest, one.least ?? one.cents);
        count(span.high, one.incoming ? one.earliest : one.latest, one.most ?? one.cents);
      }
      return { day, payments: payments.map(({ least: _least, most: _most, ...row }) => row) };
    });
    // A usual week costs 180 €, a thrifty one 120 € and a dear one 260 €.
    let [expected, low, high] = [balance, balance, balance];
    const expectedDays = paymentDays.map(({ day, payments }) => {
      expected += payments.reduce((sum, payment) => sum + payment.cents, 0) - 2571;
      low += (span.low.get(day) ?? 0) - 3714;
      high += (span.high.get(day) ?? 0) - 1714;
      return { day, payments, expectedBalance: expected, low, high };
    });
    const awaited = [{ name: "Gehaltsabrechnung Oktober", earliest: iso(-6), latest: iso(0) }, { name: "Gehaltsabrechnung November", earliest: iso(25), latest: iso(31) }].filter((one) => one.latest >= iso(-back) && one.earliest <= iso(ahead));
    return { today: iso(0), knownUntil: iso(KNOWN), awaited, balance, balanceText: euro(balance), groups: ["Miete und Wohnen", "Lebensmittel", "Auto und Tanken", "Versicherungen", "Freizeit"].map((name, at) => ({ id: at + 1, name, rest: false })).concat([{ id: null as unknown as number, name: "Übrige", rest: true }]), booked, expected: expectedDays, nextSalary: "2026-11-28", outUntilSalary: "1.240,00 €", lowestUntilSalary: "312,40 €", lowestDay: "2026-11-27" };
  },
  // #91: four accounts, one of which differs, one misses a quarter and one is kept without statements.
  account_months: (args) => {
    const count = Number(args?.count ?? 12);
    const now = new Date(Date.UTC(2026, 10, 1));
    const months = Array.from({ length: count }, (_, at) => new Date(Date.UTC(now.getUTCFullYear(), now.getUTCMonth() - (count - 1 - at), 1)).toISOString().slice(0, 7));
    const row = (id: number, name: string, rhythm: string | null, state: (month: string, at: number) => string, base: number) => ({
      id,
      name,
      rhythm,
      months: months.map((month, at) => {
        const s = state(month, at);
        return { month, state: s, closing: s === "agrees" || s === "differs" ? base + at * 1500 + (at % 3) * 900 : null, statement: s === "agrees" || s === "differs" ? 100 + at : null, document: s === "agrees" || s === "differs" ? 3 : null };
      }),
    });
    return [
      row(1, "Girokonto", "monatlich", (month, at) => (at === count - 1 ? "none" : month === "2026-03" ? "differs" : "agrees"), 180000),
      row(2, "Tagesgeld", "vierteljährlich", (month, at) => (at === count - 1 ? "none" : month >= "2026-07" ? "missing" : month < "2025-01" ? "none" : "agrees"), 500000),
      row(3, "Kreditkarte", "monatlich", (_, at) => (at === count - 1 ? "none" : "agrees"), 20000),
      row(4, "Bargeld", null, (month) => (month >= "2026-01" ? "without" : "none"), 0),
      row(5, "Geschäftsanteile", null, (month) => (month === "2025-12" ? "agrees" : "none"), 16000),
      row(6, "Fondsdepot", null, (month) => (month >= "2025-11" ? "without" : "none"), 0),
    ];
  },
  account_statements: (args) =>
    Array.from({ length: [4, 6].includes(Number(args?.account)) ? 0 : Number(args?.account) === 5 ? 1 : 12 }, (_, at) => {
      const month = 10 - at;
      const differs = month === 3 && Number(args?.account) === 1;
      const pad = (value: number) => String(value).padStart(2, "0");
      return { statement: 100 + at, document: 3, from: `2026-${pad(Math.max(1, month))}-01`, to: `2026-${pad(Math.max(1, month))}-28`, count: 20 + at, opening: "2.257,55 €", came: "+2.594,40 €", went: "-2.506,28 €", computed: "2.345,67 €", bank: differs ? "2.346,67 €" : "2.345,67 €", difference: differs ? "1,00 €" : null };
    }),
  account_pairs: () => [
    { from: "Girokonto", to: "Tagesgeld", count: 10, cents: 500000, text: "5.000,00 €", unsure: 0, bookings: [1, 2] },
    { from: "Girokonto", to: null, count: 1, cents: 7000, text: "70,00 €", unsure: 1, bookings: [3] },
  ],
  balance_days: (args) => {
    const from = new Date(String(args?.from ?? "2026-01-01"));
    const to = new Date(String(args?.to ?? "2026-10-31"));
    const total: { day: string; cents: number }[] = [];
    const giro: { day: string; cents: number }[] = [];
    const savings: { day: string; cents: number }[] = [];
    for (let at = 0, day = from; day <= to; at += 1, day = new Date(day.getTime() + 86400000)) {
      const month = Math.floor(at / 30.4);
      const inMonth = at % 30.4;
      const g = 180000 + month * 40000 + (inMonth < 2 ? 0 : -78000) - inMonth * 1400 + (inMonth > 27 ? 259440 : 0);
      const s = 300000 + month * 25000;
      const iso = day.toISOString().slice(0, 10);
      giro.push({ day: iso, cents: Math.round(g) });
      savings.push({ day: iso, cents: s });
      total.push({ day: iso, cents: Math.round(g) + s });
    }
    return { accounts: [{ id: 1, name: "Girokonto", days: giro }, { id: 2, name: "Tagesgeld", days: savings }], total };
  },
  evaluation_period: (args) => {
    const { keys, first, lastDay } = mockPeriod(args);
    const sum = (cents: number, count = 1) => ({ cents, text: `${(cents / 100).toFixed(2)} €`, count });
    const ofYear = (key: string) => Number(key.slice(5, 7)) - 1;
    const income = keys.map((key) => (key > MOCK_MONTH ? sum(0, 0) : sum(259440 + (ofYear(key) === 4 ? 19460 : 0))));
    const spending = keys.map((key) => (key > MOCK_MONTH ? sum(0, 0) : sum([182310, 141220, 168900, 152040, 201330, 139870, 233110, 147650, 158220, 149990, 151000, 210000][ofYear(key)] ?? 0)));
    const total = (rows: { cents: number; count: number }[]) => sum(rows.reduce((s, r) => s + r.cents, 0), rows.reduce((s, r) => s + r.count, 0));
    const part = (id: number | null, name: string | null, cents: number) => ({ id, name, income: false, sum: sum(cents, 3) });
    return {
      first, last: lastDay, income, spending, incomeTotal: total(income), spendingTotal: total(spending), balance: sum(0), parties: [{ id: 12, name: "Wohnbau Musterstadt eG", income: false, sum: sum(780000, 10) }, { id: 2, name: "Beispiel Markt", income: false, sum: sum(341220, 40) }, { id: null, name: null, income: false, sum: sum(22950, 4) }, { id: 1, name: "Beispiel Software GmbH", income: true, sum: sum(2594400, 10) }], previousIncome: sum(0), previousSpending: sum(0),
      // The categories as the steps sum them, so "Wofür" and the grid agree as they do with the core.
      categories: ((answers.evaluation_steps?.(args) ?? { grid: [] }) as { grid: { id: number | null; name: string | null; months: number[] }[] }).grid.map((row) => part(row.id, row.name, row.months.reduce((a, b) => a + b, 0))),
    };
  },
  // The payslips of January to October 2026, March missing, within the asked months; null when none falls into them.
  salary_period: (args) => {
    const { keys } = mockPeriod(args);
    const months = Array.from({ length: 10 }, (_, at) => ({ month: `2026-${String(at + 1).padStart(2, "0")}`, missing: at === 2, payslips: at === 2 ? [] : [5], bookings: at === 2 ? [] : [1], amounts: at === 2 ? [] : [{ field: "brutto", label: "Brutto", cents: 410000, text: "4.100,00 €" }, { field: "lohnsteuer", label: "Lohnsteuer", cents: 61233, text: "612,33 €" }, { field: "netto", label: "Netto", cents: 259440, text: "2.594,40 €" }], paidText: at === 2 ? null : at === 4 ? "2.544,40 €" : "2.594,40 €", differenceText: at === 4 ? "-50,00 €" : null })).filter((month) => keys.includes(month.month));
    if (months.length === 0) return null;
    const read = months.filter((month) => !month.missing).length;
    const euro = (cents: number) => `${Math.floor(cents / 100).toLocaleString("de-DE")},${String(cents % 100).padStart(2, "0")} €`;
    const amount = (field: string, label: string, cents: number) => ({ field, label, cents: cents * read, text: euro(cents * read) });
    return { missing: months.length - read, totals: [amount("brutto", "Brutto", 410000), amount("lohnsteuer", "Lohnsteuer", 61233), amount("netto", "Netto", 259440)], months };
  },
  list_recurring: () => [
    { party: 11, name: "Beispiel Musik", incoming: false, rhythm: "monatlich", since: "2025-04-05", last: "2026-03-05", next: "2026-04-05", count: 12, cents: -1199, text: "11,99 €", perYearCents: -14388, perYearText: "-143,88 €", change: "seit August 2025 2,00 € mehr", ended: false, category: "Abos und Medien", bookings: [21, 22], history: ["2025-04-05", "2025-05-05", "2025-06-05", "2025-07-05", "2025-08-05", "2025-09-05", "2025-10-05", "2025-11-05", "2025-12-05", "2026-01-05", "2026-02-05", "2026-03-05"].map((day, at) => ({ booking: 120 + at, day, cents: at < 4 ? -999 : -1199, text: at < 4 ? "9,99 €" : "11,99 €" })) },
    { party: 12, name: "Wohnbau Musterstadt eG", incoming: false, rhythm: "monatlich", since: "2024-01-03", last: "2026-03-03", next: "2026-04-03", count: 27, cents: -78000, text: "780,00 €", perYearCents: -936000, perYearText: "-9.360,00 €", change: null, ended: false, category: "Miete und Wohnen", bookings: [31], history: [{ booking: 4, day: "2026-03-03", cents: -78000, text: "780,00 €" }] },
    { party: 13, name: "Beispiel Film", incoming: false, rhythm: "monatlich", since: "2025-01-20", last: "2025-06-20", next: null, count: 6, cents: -1399, text: "13,99 €", perYearCents: -16788, perYearText: "-167,88 €", change: null, ended: true, category: "Abos und Medien", bookings: [41], history: [] },
  ],
  list_hints: () => [
    { kind: "fees", key: "fees:2026", numbers: "2", subject: "Bankgebühren", line: "2026: 8,45 € in 2 Buchungen", cents: 845, text: "8,45 €", bookings: [5, 6], documents: [] },
    { kind: "rose", key: "rose:11", numbers: "1199", subject: "Beispiel Musik", line: "seit August 2025 2,00 € mehr, 143,88 € im Jahr", cents: 14388, text: "143,88 €", bookings: [3], documents: [] },
    { kind: "above", key: "above:2", numbers: "34122", subject: "Lebensmittel", line: "2026 bis März: 341,22 € statt 250,00 €", cents: 9122, text: "91,22 €", bookings: [2, 6], documents: [] },
    { kind: "twice", key: "twice:abos", numbers: "2", subject: "Abos und Medien", line: "2 laufend: Beispiel Musik, Beispiel Film, zusammen 311,76 € im Jahr", cents: 31176, text: "311,76 €", bookings: [3], documents: [] },
  ],
  dismiss_hint: () => null,
  undismiss_hint: () => null,
  tax_years: () => [2026, 2025],
  tax_categories: () => [{ key: "arbeitsmittel", label: "Arbeitsmittel", group: "Werbungskosten", elster: "Anlage N · Werbungskosten · Arbeitsmittel" }, { key: "fortbildung", label: "Fortbildung und Studium", group: "Werbungskosten", elster: "Anlage N · Werbungskosten · Fortbildungskosten" }],
  // #92: 2026 as the drafts show it, nine sections with the two lump sums and eleven documents; 2024 holds none.
  tax_year: (args) => {
    const year = Number(args?.year ?? 2026);
    const euro = (cents: number) => `${cents < 0 ? "-" : ""}${Math.floor(Math.abs(cents) / 100).toLocaleString("de-DE")},${String(Math.abs(cents) % 100).padStart(2, "0")} €`;
    const amount = (cents: number) => ({ cents, text: euro(cents) });
    const categories: Record<string, [string, string, string]> = {
      arbeitsmittel: ["Arbeitsmittel", "Werbungskosten", "Anlage N · Werbungskosten · Arbeitsmittel"],
      fortbildung: ["Fortbildung und Studium", "Werbungskosten", "Anlage N · Werbungskosten · Fortbildungskosten"],
      fachliteratur: ["Fachliteratur", "Werbungskosten", "Anlage N · Werbungskosten · Arbeitsmittel"],
      spende: ["Spende oder Mitgliedsbeitrag", "Sonderausgaben", "Anlage Sonderausgaben · Zuwendungen"],
      vorsorge: ["Versicherung und Vorsorge", "Sonderausgaben", "Anlage Vorsorgeaufwand"],
      handwerker: ["Handwerkerleistung", "Handwerkerleistungen (§ 35a)", "Anlage Haushaltsnahe Aufwendungen · Handwerkerleistungen"],
      haushaltsnah: ["Haushaltsnahe Dienstleistung", "Haushaltsnahe Dienstleistungen (§ 35a)", "Anlage Haushaltsnahe Aufwendungen · Haushaltsnahe Dienstleistungen"],
    };
    // document, label, day paid, key, gross, share, refunded, labour, invoice only
    const rows: [number, string, string, string, number, number, number, number | null, boolean][] =
      year === 2026
        ? [
            [1, "Rechnung Monitor", "03-14", "arbeitsmittel", 28900, 100, 0, null, false],
            [2, "Rechnung Tastatur", "05-02", "arbeitsmittel", 7990, 100, 0, null, false],
            [3, "Rechnung Bürostuhl", "09-19", "arbeitsmittel", 22000, 20, 0, null, false],
            [4, "Studiengebühr Wintersemester", "10-01", "fortbildung", 144000, 100, 96000, null, false],
            [5, "Fachbuch Datenbanken", "02-11", "fachliteratur", 4990, 100, 0, null, false],
            [6, "Zeitschrift, Jahresabo", "01-03", "fachliteratur", 3650, 100, 0, null, false],
            [7, "Spende Tierheim", "12-12", "spende", 10000, 100, 0, null, false],
            [8, "Mitgliedsbeitrag Förderverein", "01-15", "spende", 5000, 100, 0, null, false],
            [9, "Beitragsbescheid Haftpflicht", "01-15", "vorsorge", 7440, 100, 0, null, false],
            [10, "Rechnung Heizungswartung", "11-08", "handwerker", 52000, 100, 0, 31000, true],
            [11, "Rechnung Schornsteinfeger", "10-14", "haushaltsnah", 6800, 100, 0, null, false],
          ]
        : year === 2025
          ? [
              [21, "Rechnung Laptop", "04-02", "arbeitsmittel", 89999, 60, 0, null, false],
              [22, "Studiengebühr Sommersemester", "04-01", "fortbildung", 144000, 100, 96000, null, false],
              [23, "Rechnung Heizungswartung", "11-20", "handwerker", 48000, 100, 0, 29000, false],
            ]
          : [];
    const entry = ([document, label, day, key, gross, share, refunded, labour, invoice]: (typeof rows)[number]) => {
      const counted = key === "handwerker" ? Math.round((Math.max(0, Math.min(labour ?? 0, gross) - refunded) * share) / 100) : Math.round((Math.max(0, gross - refunded) * share) / 100);
      return {
        document, booking: null, label, day: `${year}-${day}`, gross: amount(gross), counted: amount(counted),
        notes: invoice ? ["Jahr nach Rechnungsdatum, keine Zahlung gefunden"] : [], category: key,
        reckoning: { kind: key === "handwerker" ? (labour === null ? "noLabour" : "labour") : "amount", gross: amount(gross), refunded: amount(refunded), labour: labour === null ? null : amount(Math.min(labour, gross)), sharePercent: share },
        madeAt: `${year}-10-02`,
      };
    };
    const entries = rows.map(entry).sort((a, b) => a.day.localeCompare(b.day));
    const sections = Object.keys(categories).flatMap((key) => {
      const own = entries.filter((one) => one.category === key);
      if (own.length === 0) return [];
      const [label, group, elster] = categories[key] ?? ["", "", ""];
      return [{ category: { key, label, group, elster }, entries: own, counted: amount(own.reduce((sum, one) => sum + one.counted.cents, 0)) }];
    });
    const values = year >= 2023 && year <= 2026;
    const rate = year === 2026 ? 38 : 30;
    const commute = values && year >= 2025 ? { km: 18, days: 150, firstKm: 18, firstRate: amount(rate), restKm: 0, restRate: amount(38), full: amount(18 * 150 * rate), cap: null, employer: amount(12000), result: amount(18 * 150 * rate - 12000) } : null;
    const homeoffice = values && year >= 2025 ? { days: 60, perDay: amount(600), full: amount(36000), max: amount(126000), result: amount(36000) } : null;
    const sum = (group: string) => sections.filter((one) => one.category.group === group).reduce((total, one) => total + one.counted.cents, 0);
    const werbungskosten = sum("Werbungskosten") + (commute?.result.cents ?? 0) + (homeoffice?.result.cents ?? 0);
    const months = Array.from({ length: 12 }, (_, at) => {
      const own = entries.filter((one) => Number(one.day.slice(5, 7)) === at + 1);
      return { month: at + 1, count: own.length, gross: amount(own.reduce((total, one) => total + one.gross.cents, 0)), fromInvoice: own.filter((one) => one.notes.length > 0).length };
    });
    return {
      year, notice: "Keine Steuerberatung, bitte alles selbst prüfen.", valuesSource: values ? (year === 2026 ? "Steueränderungsgesetz 2025, Stand 31.10.2026" : "geprüft am 31.10.2026") : null,
      profile: { commuteKm: commute ? 18 : 0, commuteDays: commute ? 150 : 0, ownCar: true, employerCommuteCents: commute ? 12000 : 0, homeofficeDays: commute ? 60 : 0 },
      sections, entfernungspauschale: commute?.result ?? null, homeoffice: homeoffice?.result ?? null, werbungskosten: amount(werbungskosten),
      pauschbetrag: values ? amount(123000) : null, abovePauschbetrag: values ? amount(Math.max(0, werbungskosten - 123000)) : null, belowPauschbetrag: values ? amount(Math.max(0, 123000 - werbungskosten)) : null,
      erstausbildung: amount(0), haushaltReduction: values ? amount(Math.round(sum("Haushaltsnahe Dienstleistungen (§ 35a)") / 5)) : null, handwerkerReduction: values ? amount(Math.round(sum("Handwerkerleistungen (§ 35a)") / 5)) : null,
      groups: [...new Set(sections.map((one) => one.category.group))].map((group) => ({ group, heading: group === "Werbungskosten" ? "Anlage N · Werbungskosten" : group, counted: amount(group === "Werbungskosten" ? werbungskosten : sum(group)) })),
      commute, homeofficeParts: homeoffice, months, byDay: entries,
    };
  },
  tax_beside: () => {
    const amount = (cents: number) => ({ cents, text: `${(cents / 100).toFixed(2).replace(".", ",")} €` });
    const line = (kind: string, label: string, earlier: number, later: number) => ({ kind, label, earlier: amount(earlier), later: amount(later), difference: later === earlier ? null : { cents: later - earlier, text: `${later > earlier ? "+" : ""}${((later - earlier) / 100).toFixed(2).replace(".", ",")} €` } });
    return {
      earlier: 2025, later: 2026, running: "2026-12-01",
      lines: [
        line("group", "Werbungskosten", 201999, 224530), line("section", "Entfernungspauschale", 69000, 90600), line("section", "Homeoffice-Pauschale", 36000, 36000), line("section", "Arbeitsmittel", 53999, 41290), line("section", "Fortbildung und Studium", 48000, 48000), line("section", "Fachliteratur", 0, 8640),
        line("group", "Sonderausgaben", 0, 22440), line("section", "Spende oder Mitgliedsbeitrag", 0, 15000), line("section", "Versicherung und Vorsorge", 0, 7440),
        line("group", "Haushaltsnahe Dienstleistungen (§ 35a)", 0, 6800), line("section", "Haushaltsnahe Dienstleistung", 0, 6800),
        line("group", "Handwerkerleistungen (§ 35a)", 29000, 31000), line("section", "Handwerkerleistung", 29000, 31000),
      ],
      alone: [{ label: "Fachliteratur", has: 2026, lacks: 2025, last: "2026-02-11" }, { label: "Spende oder Mitgliedsbeitrag", has: 2026, lacks: 2025, last: "2026-12-12" }],
    };
  },
  set_tax_profile: () => null,
  // #90: a chat of four questions, two of which made an "Aufstellung", and an older one pinned.
  list_chats: () => [
    { id: 1, title: "Was habe ich im März ausgegeben?", createdAt: "2026-03-30T10:00:00Z", pinned: false, range: 2026, lastAsked: new Date().toISOString() },
    { id: 2, title: "Wohin ging die Miete?", createdAt: "2026-02-01T10:00:00Z", pinned: true, range: null, lastAsked: "2026-02-01T10:00:00Z" },
    { id: 3, title: "Gitarrensaiten", createdAt: "2026-01-10T10:00:00Z", pinned: false, range: null, lastAsked: "2026-01-10T10:00:00Z" },
  ],
  chat_messages: () => {
    const steps = (tool: string, asked: string, found: string) => [{ tool, asked, found, ms: 3200 }];
    return [
      { id: 1, role: "owner", text: "Was habe ich im März ausgegeben?", sources: [], askedAt: "2026-03-30T10:00:00Z", steps: [], proofs: [], checked: 0, breakdowns: 0 },
      { id: 2, role: "archive", text: "Im März 2026 hast du 1.689,00 € ausgegeben. Am meisten ging für Miete und Wohnen weg, 780,00 €.", sources: [{ document: 1, booking: null, label: "Rechnung Beispiel Musik 2026-03" }, { document: null, booking: 4, label: "Wohnbau Musterstadt eG · 03.03.2026" }], askedAt: "2026-03-30T10:00:05Z", steps: steps("Einnahmen und Ausgaben", "2026, 03", "03/2026: Einnahmen 2.594,40 €, Ausgaben 1.689,00 €"), proofs: [{ amount: "1.689,00€", step: 0, sources: [0] }, { amount: "780,00€", step: 0, sources: [1] }], checked: 2, breakdowns: 0 },
      { id: 3, role: "owner", text: "Und für Lebensmittel im ganzen Jahr?", sources: [], askedAt: "2026-03-30T10:01:00Z", steps: [], proofs: [], checked: 0, breakdowns: 0 },
      { id: 4, role: "archive", text: "Für Lebensmittel gingen 2026 bisher 3.412,20 € weg.", sources: [{ document: null, booking: 2, label: "Beispiel Markt · 25.03.2026" }], askedAt: "2026-03-30T10:01:06Z", steps: steps("Kategorie", "Lebensmittel, 2026", "2026 Ausgaben Lebensmittel: 3.412,20 € in 40 Buchungen"), proofs: [{ amount: "3.412,20€", step: 0, sources: [0] }], checked: 1, breakdowns: 1 },
      { id: 5, role: "owner", text: "Und die Miete?", sources: [], askedAt: "2026-03-30T10:02:00Z", steps: [], proofs: [], checked: 0, breakdowns: 0 },
      { id: 6, role: "archive", text: "Die Miete betrug 2026 bisher 7.800,00 €.", sources: [{ document: null, booking: 4, label: "Wohnbau Musterstadt eG · 03.03.2026" }], askedAt: "2026-03-30T10:02:05Z", steps: steps("Kategorie", "Miete, 2026", "2026 Ausgaben Miete und Wohnen: 7.800,00 € in 10 Buchungen"), proofs: [{ amount: "7.800,00€", step: 0, sources: [0] }], checked: 1, breakdowns: 1 },
      { id: 7, role: "owner", text: "Welche Rechnungen sind offen?", sources: [], askedAt: "2026-03-30T10:03:00Z", steps: [], proofs: [], checked: 0, breakdowns: 0 },
      { id: 8, role: "archive", text: "Offen ist die Rechnung der Stadtwerke über 85,00 €.", sources: [{ document: 4, booking: null, label: "Rechnung Stadtwerke Musterstadt 2026-02" }], askedAt: "2026-03-30T10:03:04Z", steps: steps("Offene Rechnungen", "2026", "Stadtwerke Musterstadt: 85,00 €, überfällig"), proofs: [{ amount: "85,00€", step: 0, sources: [0] }], checked: 1, breakdowns: 0 },
    ];
  },
  search_chats: (args) => (String(args?.text ?? "").toLowerCase().includes("miete") ? [1, 2] : []),
  pin_chat: () => null,
  rename_chat: () => null,
  chat_starters: () => ["Wie viel ging 2026 für Lebensmittel weg?", "Was kam 2026 von Beispiel Software GmbH?", "Welche Rechnungen sind noch offen?"],
  chat_breakdown: (args) => {
    const rent = args?.message === 6;
    const months = Array.from({ length: 10 }, (_, at) => {
      const cents = rent ? 78000 : 30000 + ((at * 7) % 5) * 2300;
      return { month: `2026-${String(at + 1).padStart(2, "0")}`, count: rent ? 1 : 4, cents, text: `${(cents / 100).toFixed(2).replace(".", ",")} €`, share: 100, bookings: rent ? [4] : [2, 6] };
    });
    const sum = months.reduce((total, month) => total + month.cents, 0);
    return { title: rent ? "Miete und Wohnen 2026" : "Lebensmittel 2026", period: "Januar bis Oktober 2026", direction: "out", count: months.reduce((total, month) => total + month.count, 0), sum, sumText: `${(sum / 100).toFixed(2).replace(".", ",")} €`, meanText: `${(sum / 1000).toFixed(2).replace(".", ",")} €`, highest: "März 2026 mit 393,20 €", lowest: "Januar 2026 mit 300,00 €", months, jump: { from: "2026-01-01", to: "2026-12-31", category: rent ? 1 : 2, party: null, text: null, direction: "out" }, changed: rent ? null : "Seit dem 03.11.2026 hat sich das Archiv geändert" };
  },
  assign_tax: () => null,
  unassign_tax: () => null,
  rename_account: () => null,
  account_kind_options: () => ({
    kinds: [["giro", "Girokonto", "statements"], ["savings", "Tagesgeld oder Sparkonto", "statements"], ["card", "Kreditkarte", "statements"], ["shares", "Geschäftsanteile", "none"], ["depot", "Depot", "none"], ["cash", "Bargeld", "none"], ["other", "Anderes", "statements"]].map(([code, label, expects]) => ({ code, label, expects })),
    rhythms: [["statements", "wie die Auszüge"], ["monthly", "monatlich"], ["quarterly", "vierteljährlich"], ["yearly", "jährlich"], ["none", "keine"]].map(([code, label]) => ({ code, label, expects: null })),
  }),
  set_account_kind: () => null,
  set_depot_value: () => null,
  remove_depot_value: () => null,
  list_folders: () => [{ id: 1, path: "D:\\Beispiel\\Eingang", isInbox: true, problem: null, taken: 12, leftOut: 3 }],
  folder_left_out: () => [{ name: "Tabelle.xlsx", reason: "andere Art" }, { name: "Foto.heic", reason: "andere Art" }, { name: "Notizen.txt", reason: "andere Art" }],
  add_folder: () => ({ folders: [{ id: 1, path: "D:\\Beispiel\\Eingang", isInbox: true, problem: null, taken: 12, leftOut: 3 }], ask: { files: 10000, readable: 500 } }),
  add_folder_anyway: () => [{ id: 1, path: "D:\\Beispiel\\Eingang", isInbox: true, problem: null, taken: 12, leftOut: 3 }],
  downloads_state: () => ({ on: false, taken: 0, leftOut: 0, lying: 0 }),
  list_mailboxes: () => [],
  list_parties: () => [
    { id: 1, name: "Beispiel Markt", category: 1, categoryBy: "model", bookings: 42, documents: 3, spellings: ["BEISPIEL MARKT GMBH", "Beispiel-Markt Filiale 12"] },
    { id: 2, name: "Bäckerei Muster", category: null, categoryBy: null, bookings: 300, documents: 0, spellings: ["Muster Bäckerei"] },
    { id: 3, name: "Stadtwerke Musterstadt", category: null, categoryBy: null, bookings: 12, documents: 4, spellings: ["Stadtwerke Musterstadt GmbH"] },
  ],
  party_spellings: (args) => (args?.party === 1 ? [{ id: 11, spelling: "BEISPIEL MARKT GMBH", bookings: 40, documents: 3 }, { id: 12, spelling: "Beispiel-Markt Filiale 12", bookings: 2, documents: 0 }] : [{ id: 20, spelling: "Muster Bäckerei", bookings: 300, documents: 0 }]),
  rename_party: () => null,
  set_party_category: () => null,
  merge_parties: () => 7,
  split_spelling: () => 8,
  undo_party_change: () => null,
  // As many as the owner has, so the opened list of a category scrolls (#96).
  list_categories: () =>
    ["Lebensmittel", "Miete und Wohnen", "Strom und Heizung", "Auto und Tanken", "Bus und Bahn", "Restaurant und Café", "Abos und Medien", "Telefon und Internet", "Versicherungen", "Kleidung", "Drogerie", "Gesundheit", "Sport", "Freizeit", "Reisen", "Geschenke", "Spenden", "Haushalt", "Garten", "Bücher", "Bildung", "Kinder", "Haustier", "Bargeld", "Gebühren", "Steuern", "Gehalt", "Erstattungen"].map((name, at) => ({ id: at + 1, name, direction: at < 26 ? "out" : "in" })),
  name_templates: () => ({ templates: [{ kind: "invoice", template: "", defaultTemplate: "Rechnung {absender} {monat}" }], placeholders: [{ name: "absender", meaning: "der Absender" }] }),
  archive_info: () => ({ folder: "C:\\Beispiel\\Finanzarchiv", parts: "finanzarchiv.db, Ordner „Archiv“ und „Sicherungen“", documents: 5, bookings: 120, accounts: 1, snapshots: [{ name: "finanzarchiv-20260302T080000Z-taeglich.db", takenAt: "2026-03-02T08:00:00Z", reason: "täglich" }], pdf: "bereit" }),
  model_status: () => ({ name: "gemma4:12b-it-qat", address: "http://127.0.0.1:11434", reached: true, installed: true, problem: null, defaultName: "gemma4:12b-it-qat", waiting: 2, workers: 2, defaultWorkers: 2, withoutModel: false }),
  list_models: () => [{ name: "beispiel:1b", size: "812 MB", default: false }, { name: "gemma4:12b-it-qat", size: "8,1 GB", default: true }],
  choose_model: () => null,
  set_workers: () => null,
  set_without_model: () => null,
  recheck_model: () => null,
  export_tax_year: () => ({ status: "notEmpty", line: null }),
  export_tax_year_anyway: () => ({ status: "written", line: "Steuern 2026.csv und 2 Dokumente geschrieben" }),
  export_documents: (args) => ({ status: "written", line: `Dokumente.csv mit ${(args?.documents as number[] | undefined)?.length ?? 0} Zeilen geschrieben` }),
  export_bookings: () => ({ status: "written", line: "Umsätze.csv mit 306 Zeilen geschrieben" }),
  reveal_export: () => null,
  trash_info: () => ({ files: 3, size: "1 MB" }),
  reveal_trash: () => null,
  empty_trash: () => 3,
};

/** `?mock=empty`, `?mock=error` or `?mock=slow`: the lists answer empty, with an error, or after 1.5 s (#51). `?mock=nopage` renders no page (#55). */
const mode = new URLSearchParams(window.location.search).get("mock") ?? "";
const LISTS = ["list_documents", "list_accounts", "list_orders", "review_groups", "list_bookings", "list_booking_months", "list_recurring"];
const settingsParam = new URLSearchParams(window.location.search).get("view") === "settings";
/** Whether Einstellungen is the view shown: opened by the address, or reached by a click in the window (#165). */
const settingsView = () => settingsParam || document.querySelector("[data-settings]") !== null;
/** What the pages of Einstellungen read, and which of it is a list that can be empty (#114). */
const SETTINGS_READS = ["list_folders", "downloads_state", "list_mailboxes", "name_templates", "list_categories", "list_parties", "model_status", "list_models", "archive_info", "trash_info", "background_settings"];
const SETTINGS_LISTS = ["list_folders", "list_mailboxes", "list_categories", "list_parties"];
/** Invented partners for Einstellungen › Partner, enough that the list reaches the lower edge and scrolls (#165). */
const SETTINGS_PARTIES = ["Beispiel Markt", "Bäckerei Muster", "Stadtwerke Musterstadt", ...["Beispiel", "Muster", "Probe", "Demo"].flatMap((first) => ["Buchhandlung", "Garten", "Kino", "Möbel", "Fitness", "Optik", "Apotheke", "Werkstatt"].map((second) => `${first} ${second}`))].map((name, at) => ({
  id: at + 1,
  name,
  category: at % 5 === 1 ? null : (at % 26) + 1,
  categoryBy: at % 5 === 1 ? null : at % 2 === 0 ? "model" : "owner",
  bookings: 0,
  documents: 0,
  spellings: [name.toUpperCase(), `${name} GmbH`],
}));
/**
 * In Einstellungen (#165) every page has something to show: three folders, one of them not reachable, two mailboxes,
 * one of them without its login, so the dot of a problem stands at both pages, in their rows and as the line at the
 * top, the downloads watched with files that lay there, every template of a name, and partners enough to scroll.
 * Start keeps its answers.
 */
const SETTINGS_ANSWERS: Record<string, (args: Args) => unknown> = {
  list_folders: () => [
    { id: 1, path: "D:\\Beispiel\\Eingang", isInbox: true, problem: null, taken: 12, leftOut: 3 },
    { id: 2, path: "D:\\Beispiel\\Belege", isInbox: false, problem: null, taken: 40, leftOut: 0 },
    { id: 3, path: "E:\\Beispiel\\Scans aus dem Arbeitszimmer\\Belege und Quittungen des laufenden Jahres", isInbox: false, problem: "Der Ordner ist nicht erreichbar.", taken: 1200, leftOut: 0 },
  ],
  recheck_folders: () => SETTINGS_ANSWERS.list_folders?.({}),
  downloads_state: () => ({ on: true, taken: 6, leftOut: 20, lying: 4 }),
  list_mailboxes: () => [
    { id: 1, address: "beispiel.postfach@example.com", checkedAt: "2026-11-30T08:00:00Z", problem: null, readAt: "2026-11-30T08:05:00Z", looked: 412, taken: 9 },
    { id: 2, address: "muster@example.com", checkedAt: "2026-11-30T08:00:00Z", problem: "Gmail hat die Anmeldung abgelehnt.", readAt: null, looked: 0, taken: 0 },
  ],
  test_mailbox: () => SETTINGS_ANSWERS.list_mailboxes?.({}),
  open_folder: () => null,
  set_downloads: (args) => ({ on: Boolean(args?.on), taken: 6, leftOut: 20, lying: args?.on ? 4 : 0 }),
  recheck_downloads: () => ({ on: true, taken: 10, leftOut: 20, lying: 0 }),
  add_category: () => answers.list_categories?.({}),
  rename_category: () => answers.list_categories?.({}),
  remove_category: () => answers.list_categories?.({}),
  set_name_template: () => null,
  name_templates: () => ({
    templates: ["invoice", "receipt", "statement", "payslip", "payroll", "delivery", "notice", "contract"].map((kind) => ({ kind, template: "", defaultTemplate: kind === "statement" ? "{datum}_{absender}_Kontoauszug" : kind === "payslip" ? "{monat}_{absender}_Gehaltsabrechnung" : "{datum}_{absender}_{thema}" })),
    placeholders: [
      { name: "datum", meaning: "2026-03-14" },
      { name: "monat", meaning: "2026-03" },
      { name: "absender", meaning: "Beispiel Strom" },
      { name: "thema", meaning: "Abschlag März" },
      { name: "nummer", meaning: "RE-4711" },
      { name: "betrag", meaning: "84,20" },
    ],
  }),
  list_parties: () => SETTINGS_PARTIES,
  party_spellings: (args) => (SETTINGS_PARTIES.find((party) => party.id === args?.party)?.spellings ?? []).map((spelling, at) => ({ id: Number(args?.party) * 10 + at, spelling, bookings: 0, documents: 0 })),
};

let callbacks = 0;
/** How often each command was called, for the probes of `npm run check:views` (#55). */
const calls: Record<string, number> = {};
/** Each page asked, as "document:page:width", for the probe of #56. */
const asked: string[] = [];
(window as unknown as { __calls: typeof calls; __asked: typeof asked }).__calls = calls;
(window as unknown as { __asked: typeof asked }).__asked = asked;
const internals = {
  invoke: async (command: string, args: Args) => {
    if (command.startsWith("plugin:event|")) return 0;
    calls[command] = (calls[command] ?? 0) + 1;
    if (command === "page_image") asked.push(`${String(args?.document)}:${String(args?.page)}:${String(args?.width)}`);
    // `?mock=nopage`: no page can be rendered (#55).
    if (mode === "nopage" && command === "page_image") throw { kind: "internal", message: "Die Seite ließ sich nicht darstellen." };
    if (LISTS.includes(command)) {
      if (mode === "empty") return command === "list_bookings" ? { rows: [], total: 0, income: "0,00 €", spending: "0,00 €" } : command === "list_booking_months" ? { months: [], days: [], newer: null, older: null, total: 0, monthsWithHits: 0 } : [];
      if (mode === "error") throw { kind: "internal", message: "Die Liste ließ sich nicht laden." };
      if (mode === "slow") await new Promise((resolve) => setTimeout(resolve, 1500));
    }
    // Einstellungen (#114): what its pages read answers empty, failing or late too, only in that view, so the other
    // views keep their answers.
    if (settingsView() && SETTINGS_READS.includes(command)) {
      if (mode === "empty" && SETTINGS_LISTS.includes(command)) return [];
      if (mode === "error") throw { kind: "internal", message: "Das ließ sich nicht laden." };
      if (mode === "slow") await new Promise((resolve) => setTimeout(resolve, 1500));
    }
    const settled = settingsView() ? SETTINGS_ANSWERS[command] : undefined;
    if (settled) return settled(args);
    const answer = answers[command];
    if (!answer) throw { kind: "internal", message: `Im Mock gibt es ${command} nicht.` };
    return answer(args);
  },
  transformCallback: () => (callbacks += 1),
  unregisterCallback: () => undefined,
  metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main", windowLabel: "main" } },
};

(window as unknown as { __TAURI_INTERNALS__: typeof internals }).__TAURI_INTERNALS__ = internals;

// `&rail`, `&fold` and `&size=klein|gross` set what the owner fits (#53) for the check of the views (#51).
{
  const params = new URLSearchParams(window.location.search);
  const set = (key: string, value: string | null) => (value === null ? window.localStorage.removeItem("finanzarchiv.layout." + key) : window.localStorage.setItem("finanzarchiv.layout." + key, value));
  set("rail", params.has("rail") ? "1" : null);
  set("documents.values", params.has("fold") ? "0" : null);
  set("bookings.detail.shown", params.has("fold") ? "0" : null);
  const size = params.get("size");
  set("size", size === "klein" || size === "gross" ? size : null);
}
(window as unknown as { __TAURI_EVENT_PLUGIN_INTERNALS__: object }).__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => undefined };

export {};
