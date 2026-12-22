import { type Args, centsOf, bookings, csvAmount, csvLines, csvRows, documents, MOCK_TODAY, mockPayers, orders, page, paid, withMarks, withOrderMark, withPayer } from "../mockArchive";

export const documentsAnswers: Record<string, (args: Args) => unknown> = {
  app_status: () => ({ version: "0.0.0-dev", archive: { state: "ready" } }),
  review_groups: () => {
    const groups = reviewGroups();
    return { groups, waiting: groups.reduce((sum, group) => sum + group.count, 0) };
  },
  review_sequence: () => {
    const asked = new Set<number>();
    return reviewGroups()
      .flatMap((group) => reviewQuestions(group.key))
      .filter((question) => {
        if (asked.has(question.document)) return false;
        asked.add(question.document);
        return true;
      });
  },
  review_questions: (args) => reviewQuestions(args?.key),
  answer_question: (args) => {
    answered.add(`${String(args?.document)}:${String(args?.key)}`);
    return null;
  },
  intake_overview: () => ({ paused: false, open: 2, running: [{ id: 9, name: "Rechnung_Nov.pdf", stage: "text", error: null }, { id: 10, name: "Scan_0032.pdf", stage: "queued", error: null }], failed: [], addedToday: 3, pdfMissing: null, waitingForModel: 0, reading: 2 }),
  list_documents: () => documents.map(withPayer).map(withMarks),
  paid_by_offer: () => ({ gross: "1.200,00 €", persons: mockPayers, suggested: 21 }),
  mark_paid_by: (args) => {
    const person = mockPayers.find((one) => one.party === args?.party);
    const ticked = (person?.transfers ?? []).filter((one) => (args?.bookings as number[] | undefined)?.includes(one.booking));
    const cents = ticked.reduce((sum, one) => sum + centsOf(one.amount), 0);
    paid.by = { ...paid.by, [Number(args?.document)]: { name: person?.name ?? "", share: `${(cents / 100).toLocaleString("de-DE", { minimumFractionDigits: 2 })} €`, day: ticked.map((one) => one.day).sort().at(-1) ?? MOCK_TODAY } };
    return null;
  },
  mark_paid_outside: (args) => {
    paid.outside = [...paid.outside, Number(args?.document)];
    return null;
  },
  undo_paid_outside: (args) => {
    paid.outside = paid.outside.filter((id) => id !== Number(args?.document));
    return null;
  },
  undo_paid_by: (args) => {
    paid.by = Object.fromEntries(Object.entries(paid.by).filter(([id]) => Number(id) !== args?.document));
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
  reveal_log: () => null,
  open_document: () => null,
  delete_documents: () => null,
  delete_consequences: (args) => deletingChosen((args?.documents as number[] | undefined) ?? []),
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
  change_kinds: (args) => {
    const chosen = (args?.documents as number[] | undefined) ?? [];
    const refused = chosen.filter((document) => document === 3).length;
    const reason = "Ein Kontoauszug mit Buchungen behält seine Art. Lösche ihn mit „Löschen …“.";
    return refused === 0 ? null : refused === 1 ? reason : `${refused} von ${chosen.length} blieben, wie sie waren. ${reason}`;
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
    values: withTheAmount(
      args?.document === 3 || args?.document === 7
        ? []
        : [
            // A sender the owner gave, without a page, and a long number, so a long value is seen to wrap.
            { field: "sender", name: "Absender", value: "Beispiel Musikhaus Notenblatt und Saiten GmbH", amount: false, source: "owner", reader: "Du", page: null, mark: null },
            { field: "order_number", name: "Bestellung", value: "428-5550193-2207164-BEISPIEL", amount: false, source: "read", reader: "Code", page: 1, mark: [0.08, 0.2, 0.4, 0.025] },
            { field: "invoice_date", name: "Datum", value: "02.03.2026", amount: false, source: "read", reader: "Modell", page: 1, mark: null },
            { field: "net", name: "Netto", value: "100,00 €", amount: true, source: "sender", reader: "E-Rechnung", page: null, mark: null },
            { field: "gross", name: "Brutto", value: "119,00 €", amount: true, source: "checked", reader: "Code", page: 1, mark: [0.08, 0.43, 0.6, 0.025] },
          ],
    ),
    paidBy: args?.document === 1 ? [{ booking: 7, account: 1, accountName: "Girokonto", day: "2026-03-05", amount: "119,00 €", incoming: false }] : [],
    payer: paid.by[Number(args?.document)] ? { party: 21, name: paid.by[Number(args?.document)]?.name ?? "", share: paid.by[Number(args?.document)]?.share ?? "", why: "Du hast es am 02.12.2026 so entschieden." } : null,
    outside: paid.outside.includes(Number(args?.document)) ? { amount: "119,00 €", why: "Du hast es am 02.12.2026 so entschieden." } : null,
    deleting: deletingOne(Number(args?.document)),
    lastChange: { change: 2, why: "Zuletzt geändert am 02.03.2026 von der App: Dokument gelesen und geprüft.", undoable: false },
  }),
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
  list_orders: () => orders.map(withOrderMark),
  order_invoice_candidates: () => [{ document: 4, name: "Rechnung Stadtwerke Musterstadt 2026-02", gross: "85,00 €", day: "2026-02-18" }],
  export_documents: (args) => ({ status: "written", line: `Dokumente.csv mit ${(args?.documents as number[] | undefined)?.length ?? 0} Zeilen geschrieben` }),
};

/** The questions answered since the page was opened, as "document:key". */
const answered = new Set<string>();

function reviewGroups(): { key: string; label: string; count: number }[] {
  return [
    { key: "check:agree", label: "Werte stimmen nicht überein" },
    { key: "check:kind", label: "Art unklar" },
    { key: "link:paid-by", label: "Von jemand anderem bezahlt?" },
  ].flatMap((group) => {
    const count = reviewQuestions(group.key).length;
    return count > 0 ? [{ ...group, count }] : [];
  });
}

/** A question of the dev answers: its document, and the fields of `ReviewQuestion` as each answer has them. */
type MockQuestion = { document: number } & Record<string, unknown>;

function reviewQuestions(key: unknown): MockQuestion[] {
  const asked: MockQuestion[] =
    key === "link:paid-by"
      ? paid.by[4]
        ? []
        : [{ document: 4, key: "link:paid-by", answer: "paidBy", name: "Rechnung Stadtwerke Musterstadt 2026-02", field: "transfer", text: "Hat Erika Beispiel diese Rechnung bezahlt?", page: 1, pages: 1, mail: false, readings: mockPayers[0]?.transfers.map((one) => ({ reader: "Erika Beispiel", printed: one.purpose, shown: `${one.day.split("-").reverse().join(".")} · ${one.amount} · ${one.purpose}`, page: null, mark: null })) ?? [] }]
      : key === "check:kind"
      ? [{ document: 5, key: "check:kind", answer: "kind", name: "Gehaltsabrechnung 2026-02", text: "Was ist das für ein Dokument?", page: 1, pages: 1, readings: [] }]
      : [{ document: 2, key: "check:agree", answer: "check", name: "Quittung Beispiel Markt 2026-03-11", text: "Ist das Brutto 34,12 €?", page: 1, pages: 2, readings: [{ reader: "Code", printed: "34,12", shown: "34,12 €", page: 1, mark: [0.08, 0.46, 0.5, 0.03] }, { reader: "Modell", printed: "34,21", shown: "34,21 €", page: 2, mark: [0.08, 0.2, 0.5, 0.03] }] }];
  return asked.filter((question) => !answered.has(`${question.document}:${String(question.key)}`));
}

const isStatement = (document: number) => documents.some((row) => row.id === document && row.kind === "statement");

/** What the core says a delete of the document shown takes along (`documents::deleting::of_one`). Document 1 is paid. */
function deletingOne(document: number) {
  const statement = isStatement(document);
  const linked = document === 1;
  return {
    goes: [statement ? "Der Kontoauszug und seine Buchungen" : "Das Dokument und seine Seiten", "Die gelesenen Werte", ...(linked ? ["Die Verknüpfung mit der Buchung"] : [])],
    stays: ["Die Datei im Papierkorb des Archivs", ...(linked && !statement ? ["Die Buchung im Konto"] : [])],
  };
}

/** What the core says a delete of the chosen documents takes along (`documents::deleting::of_chosen`). */
function deletingChosen(chosen: number[]) {
  const count = chosen.length;
  const statements = chosen.filter(isStatement).length;
  const one = count === 1;
  const goes = [one ? "Das Dokument und seine Seiten" : `${count} Dokumente und ihre Seiten`, "Die gelesenen Werte", "Ihre Verknüpfungen mit Buchungen"];
  if (statements > 0) goes.push(statements === 1 ? (one ? "Die Buchungen des Kontoauszugs" : "Die Buchungen des Kontoauszugs darunter") : `Die Buchungen der ${statements} Kontoauszüge darunter`);
  const stays = [one ? "Die Datei im Papierkorb des Archivs" : "Die Dateien im Papierkorb des Archivs"];
  if (statements < count) stays.push(statements > 0 ? "Die übrigen Buchungen im Konto, auch die, mit denen die anderen bezahlt wurden" : "Die Buchungen im Konto");
  return { goes, stays };
}

/** The value Steuern marks as the amount: the gross amount on a page, else the first amount on one, as the core marks it. */
function withTheAmount<T extends { field: string; amount: boolean; page: number | null }>(values: T[]) {
  const onPage = (value: T) => value.page !== null;
  const chosen = values.find((value) => value.field === "gross" && onPage(value)) ?? values.find((value) => value.amount && onPage(value));
  return values.map((value) => ({ ...value, theAmount: value === chosen }));
}
