import { localDay } from "../ui/day";
/** The German label of a kind of document (#10). */
export function kindLabel(kind: string): string {
  const labels: Record<string, string> = {
    invoice: "Rechnung",
    payslip: "Gehaltsabrechnung",
    receipt: "Zahlungsbeleg",
    statement: "Kontoauszug",
    payroll: "Lohnunterlage",
    delivery: "Lieferschein oder Bestellung",
    notice: "Bescheid",
    contract: "Vertrag oder Versicherung",
    other: "Sonstiges",
    unknown: "Art offen",
  };
  return labels[kind] ?? "Art offen";
}

/** The kinds the owner can give a document, in the order the window lists them (#99). */
export const KINDS = ["invoice", "receipt", "statement", "payslip", "payroll", "delivery", "notice", "contract", "other"];

/** "25.11.2026", in the time zone of the computer. */
export function formatDay(iso: string): string {
  // A civil day stays the day it names (#140): parsed as a moment it was midnight of UTC, the day before west of it.
  if (/^\d{4}-\d{2}-\d{2}$/.test(iso)) return civilDay(iso);
  return new Intl.DateTimeFormat("de-DE", { day: "2-digit", month: "2-digit", year: "numeric" }).format(new Date(iso));
}

/** What the intake found in the file: text, a scan without text, or an image. */
export function textStateLabel(state: string | null, pages: number | null): string {
  const pageCount = pages === null ? "" : pages === 1 ? "1 Seite, " : `${pages} Seiten, `;
  switch (state) {
    case "text":
      return `${pageCount}Text erkannt`;
    case "scan":
      return `${pageCount}Scan ohne Text, wird als Bild gelesen`;
    case "image":
      return "Bild, wird als Bild gelesen";
    case "table":
      return "Tabelle (CSV-Export der Bank)";
    case "mail":
      return "Text einer Mail";
    default:
      return `${pageCount}noch nicht gelesen`;
  }
}

/** Where a document stands after the checks of #16. */
export function stateLabel(state: string): string {
  switch (state) {
    case "filed":
      return "abgelegt";
    case "waiting":
      return "wartet auf dich";
    case "held":
      return "zurückgehalten";
    default:
      return "noch nicht geprüft";
  }
}

/** The line above "Warum?": who filed it and when, or why it waits. */
export function filingLine(state: string, rule: string | null, decidedAt: string | null): string {
  if (state === "filed" && rule !== null && decidedAt !== null) {
    return rule.startsWith("file.statement") ? `Als Kontoauszug abgelegt am ${formatDay(decidedAt)}.` : `Von selbst abgelegt am ${formatDay(decidedAt)}, alle Prüfungen bestanden.`;
  }
  if (state === "filed") return "Abgelegt.";
  if (state === "waiting") return "Wartet auf dich, weil:";
  if (state === "held") return "Von dir zurückgehalten, es wird nicht von selbst abgelegt.";
  return "Noch nicht geprüft.";
}

/** What the downloads gave (#28): off, or how many files were taken and left out. */
export function downloadsLine(state: { on: boolean; taken: number; leftOut: number; lying: number }): string {
  // The switch beside it says on or off (#114), the line says what it takes or what it gave.
  if (!state.on) return "Eingeschaltet nimmt das Archiv aus den Downloads nur, was wie eine Rechnung, Gehaltsabrechnung, Quittung oder ein Kontoauszug aussieht.";
  const parts = [`${state.taken} übernommen`, `${state.leftOut} ausgelassen`];
  if (state.lying > 0) parts.push(`${state.lying} lagen schon da`);
  return `${parts.join(", ")}.`;
}

/** How a mailbox stands (#29, #31): why its last login failed, or what its rounds gave. */
export function mailboxLine(mailbox: { checkedAt: string | null; problem: string | null; readAt: string | null; looked: number; taken: number }): string {
  if (mailbox.problem) return mailbox.problem;
  if (mailbox.readAt) {
    const mails = mailbox.looked === 1 ? "1 Mail" : `${mailbox.looked} Mails`;
    return `Nur lesend, zuletzt gelesen am ${formatDay(mailbox.readAt)}: ${mails} angesehen, ${mailbox.taken} mit Beleg.`;
  }
  if (mailbox.checkedAt) return "Nur lesend angemeldet, wird gleich gelesen.";
  return "Noch nicht geprüft.";
}

/** The head and the text of a mail kept as its text (#31): "Von: …" lines up to the first empty line. */
export function mailParts(text: string): { head: [string, string][]; body: string } {
  const lines = text.split("\n");
  const empty = lines.indexOf("");
  const headLines = empty < 0 ? [] : lines.slice(0, empty);
  const head: [string, string][] = headLines.map((line) => {
    const at = line.indexOf(": ");
    return at < 0 ? ["", line] : [line.slice(0, at), line.slice(at + 2)];
  });
  return { head, body: (empty < 0 ? lines : lines.slice(empty + 1)).join("\n").trim() };
}

/** What "Bestellungen" says on top (#32): how many orders wait for their invoice, and where it goes. */
export function ordersLine(orders: { invoice?: number | null }[]): string {
  const missing = orders.filter((order) => typeof order.invoice !== "number").length;
  if (orders.length === 0) return "Bestellungen, die die Mails von Amazon nennen, mit ihrer Rechnung.";
  if (missing === 0) return `Jede der ${orders.length} Bestellungen hat ihre Rechnung.`;
  const which = missing === 1 ? "1 Bestellung wartet" : `${missing} Bestellungen warten`;
  return `${which} auf die Rechnung. Lade sie bei Amazon unter „Meine Bestellungen“ herunter und lege sie in den Eingangsordner oder die Downloads, das Archiv ordnet sie über die Bestellnummer zu.`;
}

/** The state of a row of Dokumente in the words of rule 11 (#46). */
export function rowState(state: string): { tone: "ok" | "warn" | "danger" | "neutral"; label: string } {
  switch (state) {
    case "filed":
      return { tone: "ok", label: "bestätigt" };
    case "waiting":
    case "held":
      return { tone: "warn", label: "prüfen" };
    default:
      return { tone: "neutral", label: "läuft" };
  }
}

/** Of a filed invoice (#63): paid, open or overdue, as the core decided. */
export type Paid = { payment?: string | null; paymentDay?: string | null; paidBy?: string | null; paidOutside?: boolean | null };

/** The mark of a row: the payment of a filed invoice, else its state. */
export function rowMark(row: { state: string } & Paid): { tone: "ok" | "warn" | "danger" | "neutral"; label: string } {
  if (row.state === "filed" && row.payment === "paid") return { tone: "ok", label: "bezahlt" };
  // A credit note whose money came in (#167), as the core says.
  if (row.state === "filed" && row.payment === "credited") return { tone: "ok", label: "erstattet" };
  if (row.state === "filed" && row.payment === "open") return { tone: "neutral", label: "offen" };
  if (row.state === "filed" && row.payment === "overdue") return { tone: "danger", label: "überfällig" };
  return rowState(row.state);
}

/** A civil day of the core ("2026-03-15") as "15.03.2026": not a moment, so no time zone may move it. */
export function civilDay(iso: string): string {
  return `${iso.slice(8, 10)}.${iso.slice(5, 7)}.${iso.slice(0, 4)}`;
}

/** The line under the name of a row: its kind and its own date, or the day paid or due of an invoice. Never the day
 * it came, which the owner took for the document's date (#120); that day stands in the head of its values. */
export function rowDetail(row: { kind: string; day?: string | null } & Paid): string {
  const day = row.paymentDay ? civilDay(row.paymentDay) : null;
  // Another person paid it for the owner (#166): who, as the core says.
  if (row.payment === "paid" && row.paidBy) return `${kindLabel(row.kind)} · bezahlt von ${row.paidBy}`;
  // The owner said an account without statements paid it (#167).
  if (row.payment === "paid" && row.paidOutside) return `${kindLabel(row.kind)} · bezahlt, Konto ohne Auszüge`;
  if (day && row.payment === "credited") return `${kindLabel(row.kind)} · erstattet am ${day}`;
  if (day && row.payment === "paid") return `${kindLabel(row.kind)} · bezahlt am ${day}`;
  if (day && row.payment === "open") return `${kindLabel(row.kind)} · fällig am ${day}`;
  if (day && row.payment === "overdue") return `${kindLabel(row.kind)} · fällig seit ${day}`;
  return row.day ? `${kindLabel(row.kind)} · ${civilDay(row.day)}` : kindLabel(row.kind);
}

/** Whether a row has the state chosen in the filter "Zustand": its state, or "offen" and "überfällig" of an invoice. */
export function hasState(row: { state: string } & Paid, state: string): boolean {
  if (state === "") return true;
  if (state === "offen" || state === "überfällig") return rowMark(row).label === state;
  return rowState(row.state).label === state;
}

/** The line of counts under the filters: how many are shown and how many wait. */
export function countsLine(rows: { state: string }[]): string {
  const waiting = rows.filter((row) => rowState(row.state).label === "prüfen").length;
  const shown = `${rows.length.toLocaleString("de-DE")} ${rows.length === 1 ? "Dokument" : "Dokumente"}`;
  return waiting > 0 ? `${shown} · ${waiting} prüfen` : shown;
}

/** The rows a search, a kind and a state leave. */
export function filterRows<T extends { name: string; originalName: string; kind: string; state: string } & Paid>(rows: T[], search: string, kind: string, state: string): T[] {
  const words = search.toLowerCase().split(/\s+/).filter(Boolean);
  return rows.filter(
    (row) =>
      (kind === "" || row.kind === kind) &&
      hasState(row, state) &&
      words.every((word) => `${row.name} ${row.originalName}`.toLowerCase().includes(word)),
  );
}

/** "12 übernommen · 3 ausgelassen" of a watched folder (#78), nothing before its first file. */
export function folderCounts(folder: { taken: number; leftOut: number }): string {
  if (folder.taken + folder.leftOut === 0) return "";
  const taken = `${folder.taken.toLocaleString("de-DE")} übernommen`;
  return folder.leftOut > 0 ? `${taken} · ${folder.leftOut.toLocaleString("de-DE")} ausgelassen` : taken;
}

/** The state of an order: "vollständig" with an invoice or when it needs none, else "fehlt" (#46). */
export function orderState(order: { invoice: number | null; noInvoice: boolean }): { tone: "ok" | "danger"; label: string } {
  return order.invoice !== null || order.noInvoice ? { tone: "ok", label: "vollständig" } : { tone: "danger", label: "fehlt" };
}

/** The line of counts of Bestellungen. */
export function orderCountsLine(orders: { invoice: number | null; noInvoice: boolean }[]): string {
  const missing = orders.filter((order) => orderState(order).label === "fehlt").length;
  const shown = `${orders.length} ${orders.length === 1 ? "Bestellung" : "Bestellungen"}`;
  return missing > 0 ? `${shown} · ${missing} fehlt` : shown;
}

/** The day a document is filed under in time (#62): its own date, else the day it came. */
export function dayOf(row: { day?: string | null; importedAt: string }): string {
  // The local day it came (#140): the day of UTC put a document of the night into the day before.
  return row.day ?? localDay(new Date(row.importedAt));
}

const MONTHS = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];

/** The periods the documents fall into, newest first: each year and below it each of its months ("2026", "2026-03"). */
export function periodOptions(rows: { day?: string | null; importedAt: string }[]): { value: string; label: string }[] {
  const months = [...new Set(rows.map((row) => dayOf(row).slice(0, 7)))].sort().reverse();
  const options: { value: string; label: string }[] = [];
  for (const month of months) {
    const year = month.slice(0, 4);
    if (!options.some((option) => option.value === year)) options.push({ value: year, label: year });
    options.push({ value: month, label: `${MONTHS[Number(month.slice(5, 7)) - 1] ?? month} ${year}` });
  }
  return options;
}

/** The choice "from a day to a day" of the filter "Zeitraum" (#62). */
export const RANGE = "range";

/** Whether a document falls into the period: a year, a month, from a day to a day (either end may be open), or none. */
export function inPeriod(row: { day?: string | null; importedAt: string }, period: string, from = "", to = ""): boolean {
  if (period === RANGE) {
    const day = dayOf(row);
    return (from === "" || day >= from) && (to === "" || day <= to);
  }
  return period === "" || dayOf(row).startsWith(period);
}

export const ORDERS = ["new", "day", "name", "amount"] as const;
export type Order = (typeof ORDERS)[number];
export const ORDER_LABELS: Record<Order, string> = { new: "Neueste zuerst", day: "Datum des Dokuments", name: "Name", amount: "Betrag" };

/** The list in the order chosen; a document without an amount stands after those with one. */
export function sortRows<T extends { name: string; importedAt: string; day?: string | null; cents?: number | null }>(rows: T[], order: Order): T[] {
  const sorted = [...rows];
  if (order === "day") sorted.sort((a, b) => dayOf(b).localeCompare(dayOf(a)));
  else if (order === "name") sorted.sort((a, b) => a.name.localeCompare(b.name, "de"));
  else if (order === "amount") sorted.sort((a, b) => (b.cents ?? Number.NEGATIVE_INFINITY) - (a.cents ?? Number.NEGATIVE_INFINITY));
  else sorted.sort((a, b) => b.importedAt.localeCompare(a.importedAt));
  return sorted;
}

/** Every kind the archive holds, in a fixed order, "Art offen" for a document whose kind is not known. */
export function kindsOf(rows: { kind: string }[]): string[] {
  const order = [...KINDS, "unknown"];
  const held = new Set(rows.map((row) => (order.includes(row.kind) ? row.kind : "unknown")));
  return order.filter((kind) => held.has(kind));
}

/** A line of a page split where the words of the search stand in it, umlauts folded, for marking them. */
export function marked(line: string, search: string): { text: string; hit: boolean }[] {
  const fold = (text: string) => text.toLocaleLowerCase("de-DE").normalize("NFD").replace(/[̀-ͯ]/g, "");
  const words = fold(search).split(/[^\p{L}\p{N}]+/u).filter(Boolean);
  // Folding keeps the length of every letter but "ß", which is not folded, so the places stand in the line as well.
  const folded = fold(line);
  const hits = Array.from({ length: line.length }, () => false);
  for (const word of words) {
    for (let at = folded.indexOf(word); at >= 0; at = folded.indexOf(word, at + 1)) hits.fill(true, at, at + word.length);
  }
  const parts: { text: string; hit: boolean }[] = [];
  for (let at = 0; at < line.length; at += 1) {
    const hit = hits[at] ?? false;
    const last = parts.at(-1);
    if (last && last.hit === hit) last.text += line[at];
    else parts.push({ text: line[at] ?? "", hit });
  }
  return parts;
}

/** The columns of the table of Dokumente from M on (#88), in the order they appear as the list grows. */
export const DOCUMENT_COLUMNS = [
  { key: "state", label: "Zustand", width: 104 },
  { key: "day", label: "Datum", width: 92 },
  { key: "amount", label: "Betrag", width: 112 },
  { key: "kind", label: "Art", width: 120 },
  { key: "sender", label: "Absender", width: 180 },
  { key: "paid", label: "Bezahlt", width: 96 },
] as const;
export type DocumentColumn = (typeof DOCUMENT_COLUMNS)[number]["key"];
/** The name keeps at least this much, a column more appears only beside it. */
export const NAME_LEAST = 280;

/** The columns that fit a list of this width, each with its gap, the name keeping 280 px. */
export function documentColumns(width: number, gap = 12): DocumentColumn[] {
  const shown: DocumentColumn[] = [];
  let left = width - NAME_LEAST;
  for (const column of DOCUMENT_COLUMNS) {
    if (left < column.width + gap) break;
    left -= column.width + gap;
    shown.push(column.key);
  }
  return shown;
}

/** What goes and what stays when documents are deleted (#129): the bookings of a statement go with it. */
export function deleteConsequences(count: number, statements: number): { goes: string[]; stays: string[] } {
  const one = count === 1;
  const goes = [one ? "Das Dokument und seine Seiten" : `${count} Dokumente und ihre Seiten`, "Die gelesenen Werte", "Ihre Verknüpfungen mit Buchungen"];
  if (statements > 0) goes.push(statements === 1 ? (one ? "Die Buchungen des Kontoauszugs" : "Die Buchungen des Kontoauszugs darunter") : `Die Buchungen der ${statements} Kontoauszüge darunter`);
  const stays = [one ? "Die Datei im Papierkorb des Archivs" : "Die Dateien im Papierkorb des Archivs"];
  if (statements < count) stays.push(statements > 0 ? "Die übrigen Buchungen im Konto, auch die, mit denen die anderen bezahlt wurden" : "Die Buchungen im Konto");
  return { goes, stays };
}
