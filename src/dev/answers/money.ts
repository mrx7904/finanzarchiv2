import { type Args, bookings, centsOf, DAY_MS, documents, euroText, withAccountMark } from "../mockArchive";

type BookingFilter = { text?: string | null; bookings?: number[] | null };

/** The bookings a filter of "Umsätze" leaves: these bookings, or all, with the text in their party or purpose. */
function bookingsFound(filter: BookingFilter) {
  const named = filter.bookings ? bookings.filter((row) => filter.bookings?.includes(row.id)) : bookings;
  return filter.text ? named.filter((row) => `${row.party} ${row.purpose}`.toLowerCase().includes(String(filter.text).toLowerCase())) : named;
}

export const moneyAnswers: Record<string, (args: Args) => unknown> = {
  set_needs_no_document: (args) => moneyAnswers.booking_detail?.(args),
  list_accounts: () => [
    { id: 1, name: "Girokonto", iban: "DE89370400440532013000", balance: "2.345,67 €", bankBalance: "2.345,67 €", bankDay: "2026-02-28", findings: ["Am 31.03.2026 zeigt die Bank 2.346,67 €, das Archiv zählt 2.345,67 €."], missingStatement: false, byHand: false, openingFree: false, kind: "giro", expects: "statements", depot: null },
    { id: 2, name: "Tagesgeld", iban: "GB82WEST12345698765432", balance: "5.120,00 €", bankBalance: "5.120,00 €", bankDay: "2026-06-30", findings: ["Zwischen dem 30.06.2026 und dem 01.10.2026 fehlt ein Kontoauszug."], missingStatement: true, byHand: false, openingFree: false, kind: "savings", expects: "statements", depot: null },
    { id: 3, name: "Kreditkarte", iban: "DE00120300000000202051", balance: "-312,40 €", bankBalance: "-312,40 €", bankDay: "2026-10-31", findings: [], missingStatement: false, byHand: false, openingFree: false, kind: "card", expects: "statements", depot: null },
    { id: 4, name: "Bargeld", iban: null, balance: "200,00 €", bankBalance: null, bankDay: null, findings: [], missingStatement: false, byHand: true, openingFree: true, kind: "cash", expects: "none", depot: null },
    // Cooperative shares with one yearly statement and no rhythm, so no month is missing and Start has no step.
    { id: 5, name: "Geschäftsanteile", iban: "DE00500105170000000042", balance: "160,00 €", bankBalance: "160,00 €", bankDay: "2025-12-31", findings: [], missingStatement: false, byHand: false, openingFree: false, kind: "shares", expects: "none", depot: null },
    { id: 6, name: "Fondsdepot", iban: null, balance: "1.914,30 €", bankBalance: null, bankDay: null, findings: [], missingStatement: false, byHand: true, openingFree: true, kind: "depot", expects: "none", depot: { paidIn: "1.800,00 €", value: "1.914,30 €", valueDay: "2026-10-31", valueCents: 191430 } },
  ].map(withAccountMark),
  list_bookings: (args) => {
    const filter = (args?.filter ?? {}) as { offset?: number; limit?: number; around?: number | null; text?: string | null; bookings?: number[] | null };
    const found = bookingsFound(filter);
    const at = filter.around == null ? -1 : found.findIndex((row) => row.id === filter.around);
    const missing = filter.around != null && at < 0;
    const offset = at >= 0 ? Math.max(0, at - 20) : missing ? 0 : (filter.offset ?? 0);
    return { rows: found.slice(offset, offset + (filter.limit ?? 200)), offset, missing, total: found.length, income: "2.594,40 €", spending: "999,23 €" };
  },
  list_booking_months: (args) => {
    const filter = (args?.filter ?? {}) as { text?: string | null; around?: number | null; bookings?: number[] | null };
    const cents = centsOf;
    const found = bookingsFound(filter);
    const all = [...new Set(found.map((row) => row.day.slice(0, 7)))].sort().reverse();
    const jumpedTo = filter.around == null ? null : (bookings.find((row) => row.id === filter.around)?.day.slice(0, 7) ?? null);
    const anchor = jumpedTo ?? (args?.anchor as string | null) ?? null;
    const shown = all.filter((month) => anchor === null || month <= anchor).slice(0, Number(args?.count ?? 3));
    const names = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];
    const euro = (value: number) => euroText(Math.abs(value));
    const months = shown.map((month) => {
      const rows = found.filter((row) => row.day.startsWith(month));
      const income = rows.filter((row) => row.incoming).reduce((sum, row) => sum + cents(row.amount), 0);
      const spending = rows.filter((row) => !row.incoming).reduce((sum, row) => sum + cents(row.amount), 0);
      const byParty = new Map<string, number>();
      for (const row of rows.filter((one) => !one.incoming)) byParty.set(row.purpose.includes("Miete") ? "Miete und Wohnen" : row.purpose.includes("Brot") ? "Lebensmittel" : "Ohne Kategorie", (byParty.get(row.purpose.includes("Miete") ? "Miete und Wohnen" : row.purpose.includes("Brot") ? "Lebensmittel" : "Ohne Kategorie") ?? 0) + cents(row.amount));
      return { month, title: `${names[Number(month.slice(5, 7)) - 1]} ${month.slice(0, 4)}`, count: rows.length, income, spending, incomeText: `+${euro(income)}`, spendingText: euro(spending), leftText: `${income >= spending ? "+" : "-"}${euro(income - spending)}`, shares: [...byParty].sort((a, b) => b[1] - a[1]).map(([name, sum], at) => ({ id: at + 1, name, cents: sum, percent: spending > 0 ? Math.round((sum / spending) * 100) : null })), rows };
    });
    const days = [...new Set(months.flatMap((month) => month.rows.map((row) => row.day)))].sort().map((day) => {
      const rows = found.filter((row) => row.day === day);
      return { day, income: rows.filter((row) => row.incoming).reduce((sum, row) => sum + cents(row.amount), 0), spending: rows.filter((row) => !row.incoming).reduce((sum, row) => sum + cents(row.amount), 0) };
    });
    const first = shown[0];
    const last = shown.at(-1);
    return { months, days, newer: first ? (all.filter((month) => month > first).at(-1) ?? null) : null, older: last ? (all.find((month) => month < last) ?? null) : null, total: found.length, monthsWithHits: all.length };
  },
  create_hand_account: () => 5,
  set_opening_balance: () => null,
  add_hand_booking: () => 900,
  change_hand_booking: () => 1,
  remove_hand_booking: () => 1,
  undo_hand_change: () => null,
  move_to_hand_account: () => 1,
  booking_detail: (args) => {
    const row = bookings.find((booking) => booking.id === args?.booking) ?? bookings[0];
    // The bookings of January come from the CSV export, the others from the PDF of February.
    const statement = row?.day.startsWith("2026-01") ? { document: 7, name: "Kontoauszug Girokonto 2026-01", page: 1, fileType: "csv" } : { document: 3, name: "Kontoauszug Girokonto 2026-02", page: 1, fileType: "pdf" };
    const detail = { ...row, byHand: false, cents: 0, category: null, valueDay: null, candidates: [], partyYear: { party: row?.party ?? "", year: 2026, count: 3, sum: row?.amount ?? "", incoming: row?.incoming ?? false, latest: [] }, counterpart: null, statement, needsNoDocument: false, partyNeedsNoDocument: false };
    // When a booking is spending and offers a move, as the core judges it.
    const movement = (detail as { movement?: { other: string | null } | null }).movement ?? null;
    return { ...detail, spending: !detail.incoming && movement === null, offersMove: movement === null || movement.other === null };
  },
  // Document 1 and booking 3 are the invoice paid through PayPal of the showcase, everything else stands alone.
  joined_of: (args) => {
    const card = (key: string, kind: string, name: string, { day = null, amount = null, ...ids }: { day?: string | null; amount?: string | null; document?: number; booking?: number; account?: number; party?: number } = {}) => ({ key, kind, name, day, amount, document: null, booking: null, account: null, party: null, ...ids });
    const line = (from: string, to: string, why: string, undoLink: number | null = null) => ({ from, to, why, undoLink, undoMove: null });
    if (args?.document !== 1 && args?.booking !== 3) {
      const document = documents.find((row) => row.id === args?.document);
      const alone = bookings.find((row) => row.id === args?.booking);
      return { cards: [document ? card(`document:${document.id}`, "Dokument", document.name, { document: document.id }) : card(`booking:${alone?.id ?? 0}`, "Buchung", alone?.party ?? "Buchung", { day: alone?.day ?? null, amount: alone?.amount ?? null, booking: alone?.id ?? 0 })], lines: [] };
    }
    const cards = [
      card("document:1", "Rechnung", "Rechnung Beispiel Musik 2026-03", { day: "2026-03-02", amount: "119,00 €", document: 1 }),
      card("booking:3", "Buchung", "Beispiel Musik · Abo März", { day: "2026-03-21", amount: "-11,99 €", booking: 3 }),
      card("document:2", "Zahlungsbeleg", "PayPal Beispiel Musik", { day: "2026-03-04", amount: "119,00 €", document: 2 }),
      card("order:1", "Bestellung", "Amazon 123-1234567-1234567", { day: "2026-03-01", amount: "49,95 €" }),
      card("party:11", "Partner", "Beispiel Musik", { party: 11 }),
      card("document:3", "Kontoauszug", "Kontoauszug Girokonto 2026-02", { day: "2026-03-02", document: 3 }),
      card("account:1", "Konto", "Girokonto", { account: 1 }),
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
  account_months: (args) => {
    const count = Number(args?.count ?? 12);
    const now = new Date(Date.UTC(2026, 10, 1));
    const months = Array.from({ length: count }, (_, at) => new Date(Date.UTC(now.getUTCFullYear(), now.getUTCMonth() - (count - 1 - at), 1)).toISOString().slice(0, 7));
    const row = ({ id, name, rhythm, state, base }: { id: number; name: string; rhythm: string | null; state: (month: string, at: number) => string; base: number }) => ({
      id,
      name,
      rhythm,
      months: months.map((month, at) => {
        const s = state(month, at);
        return { month, state: s, lacks: s === "missing" || s === "differs", closing: s === "agrees" || s === "differs" ? base + at * 1500 + (at % 3) * 900 : null, statement: s === "agrees" || s === "differs" ? 100 + at : null, document: s === "agrees" || s === "differs" ? 3 : null };
      }),
    });
    return [
      row({ id: 1, name: "Girokonto", rhythm: "monatlich", state: (month, at) => (at === count - 1 ? "none" : month === "2026-03" ? "differs" : "agrees"), base: 180000 }),
      row({ id: 2, name: "Tagesgeld", rhythm: "vierteljährlich", state: (month, at) => (at === count - 1 ? "none" : month >= "2026-07" ? "missing" : month < "2025-01" ? "none" : "agrees"), base: 500000 }),
      row({ id: 3, name: "Kreditkarte", rhythm: "monatlich", state: (_, at) => (at === count - 1 ? "none" : "agrees"), base: 20000 }),
      row({ id: 4, name: "Bargeld", rhythm: null, state: (month) => (month >= "2026-01" ? "without" : "none"), base: 0 }),
      row({ id: 5, name: "Geschäftsanteile", rhythm: null, state: (month) => (month === "2025-12" ? "agrees" : "none"), base: 16000 }),
      row({ id: 6, name: "Fondsdepot", rhythm: null, state: (month) => (month >= "2025-11" ? "without" : "none"), base: 0 }),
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
    for (let at = 0, day = from; day <= to; at += 1, day = new Date(day.getTime() + DAY_MS)) {
      const month = Math.floor(at / 30.4);
      const inMonth = at % 30.4;
      const g = 180000 + month * 40000 + (inMonth < 2 ? 0 : -78000) - inMonth * 1400 + (inMonth > 27 ? 259440 : 0);
      const s = 300000 + month * 25000;
      const iso = day.toISOString().slice(0, 10);
      giro.push({ day: iso, cents: Math.round(g) });
      savings.push({ day: iso, cents: s });
      total.push({ day: iso, cents: Math.round(g) + s });
    }
    // The end of each week as the core gives it: each Sunday and the last day.
    const weeks = total.filter((point, at) => new Date(`${point.day}T00:00:00Z`).getUTCDay() === 0 || at === total.length - 1);
    return { accounts: [{ id: 1, name: "Girokonto", days: giro }, { id: 2, name: "Tagesgeld", days: savings }], total, weeks };
  },
  rename_account: () => null,
  account_kind_options: () => ({
    kinds: [["giro", "Girokonto", "statements"], ["savings", "Tagesgeld oder Sparkonto", "statements"], ["card", "Kreditkarte", "statements"], ["shares", "Geschäftsanteile", "none"], ["depot", "Depot", "none"], ["cash", "Bargeld", "none"], ["other", "Anderes", "statements"]].map(([code, label, expects]) => ({ code, label, expects })),
    rhythms: [["statements", "wie die Auszüge"], ["monthly", "monatlich"], ["quarterly", "vierteljährlich"], ["yearly", "jährlich"], ["none", "keine"]].map(([code, label]) => ({ code, label, expects: null })),
  }),
  set_account_kind: () => null,
  set_depot_value: () => null,
  remove_depot_value: () => null,
  export_bookings: () => ({ status: "written", line: "Umsätze.csv mit 306 Zeilen geschrieben" }),
};
