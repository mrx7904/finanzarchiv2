import type { Args } from "../mockArchive";
import { askChat, chosenIn, playedIn, stopChat } from "./chatPlay";

type Row = { id: number; role: string; choices: unknown[]; chosen?: unknown };
/**
 * What was sent to a question back, as the core keeps it: what the reply chose, else nothing picked once a message of
 * the owner follows it, else none while it is open.
 */
function chosenOf(chat: number, card: Row, after: Row[]) {
  const sent = chosenIn[`${chat}:${card.id}`];
  if (sent) return sent;
  if (card.chosen) return card.chosen;
  return after.some((row) => row.role === "owner") ? { picked: [], other: "" } : null;
}

/** A choice of a question back the app wrote, with what it holds. */
const choice = (label: string, detail: string, held: { count: number; amount: string }) => ({ label, detail, ...held, by: "app", preselected: false });

export const chatAnswers: Record<string, (args: Args) => unknown> = {
  // A chat of seven questions, two of which made an "Aufstellung", one answered by a list, one by a table, one named
  // the reading it took, one was asked back and answered, and the last is asked back with several choices; an older
  // one pinned, and one asked back with one choice, a choice holding both sides.
  list_chats: () => [
    { id: 1, title: "Was habe ich im März ausgegeben?", createdAt: "2026-03-30T10:00:00Z", pinned: false, range: 2026, depth: "detailed", lastAsked: new Date().toISOString() },
    { id: 2, title: "Wohin ging die Miete?", createdAt: "2026-02-01T10:00:00Z", pinned: true, range: null, depth: "fitting", lastAsked: "2026-02-01T10:00:00Z" },
    { id: 3, title: "Was ging an Beispiel Energie?", createdAt: "2026-01-10T10:00:00Z", pinned: false, range: null, depth: "fitting", lastAsked: "2026-01-10T10:00:00Z" },
  ],
  ask_chat: askChat,
  stop_chat: stopChat,
  chat_messages: (args) => {
    // Steps kept before their rows were kept: what they asked and found, without the parts, rows or thinking.
    const steps = (tool: string, asked: string, found: string) => [{ tool, asked, chips: [], found, ms: 40, modelMs: 3160, thinking: "", rows: [], count: 0, bookings: [] }];
    const said = (text: string) => ({ text, parts: [{ kind: "text", text }], choices: [] });
    const wrote = { model: "gemma4:12b-it-qat", inPlaceOf: null, way: { ms: 0, loadedMs: null, corrected: [], replaced: [], depth: null } };
    const asked = (id: number, text: string, askedAt: string) => ({ id, role: "owner", ...said(text), sources: [], askedAt, steps: [], proofs: [], checked: 0, breakdowns: 0, thinking: "", model: "", inPlaceOf: null, way: wrote.way });
    const spent = ["Miete und Wohnen, 780,00 €", "Lebensmittel, 412,30 €"];
    const open = [["Stadtwerke Musterstadt", "18.02.2026", "85,00 €"], ["Beispiel Reisen", "02.04.2026", "312,00 €"]];
    const talk = [
      asked(1, "Was habe ich im März ausgegeben?", "2026-03-30T10:00:00Z"),
      { id: 2, role: "archive", text: `Im März 2026 hast du 1.689,00 € ausgegeben, am meisten für\n${spent.map((item) => `- ${item}`).join("\n")}`, parts: [{ kind: "text", text: "Im März 2026 hast du 1.689,00 € ausgegeben, am meisten für" }, { kind: "list", items: spent }], choices: [], sources: [{ document: 1, booking: null, label: "Rechnung Beispiel Musik 2026-03" }, { document: null, booking: 4, label: "Wohnbau Musterstadt eG · 03.03.2026" }], askedAt: "2026-03-30T10:00:05Z", steps: steps("Einnahmen und Ausgaben", "2026, 03", "03/2026: Einnahmen 2.594,40 €, Ausgaben 1.689,00 €"), proofs: [{ amount: "1.689,00€", step: 0, sources: [0] }, { amount: "780,00€", step: 0, sources: [1] }, { amount: "412,30€", step: 0, sources: [] }], checked: 3, breakdowns: 0, thinking: "", ...wrote, way: { ...wrote.way, depth: "detailed" } },
      asked(3, "Und für Lebensmittel im ganzen Jahr?", "2026-03-30T10:01:00Z"),
      { id: 4, role: "archive", ...said("Für Lebensmittel gingen 2026 bisher 3.412,20 € weg."), sources: [{ document: null, booking: 2, label: "Beispiel Markt · 25.03.2026" }], askedAt: "2026-03-30T10:01:06Z", steps: steps("Kategorie", "Lebensmittel, 2026", "2026 Ausgaben Lebensmittel: 3.412,20 € in 40 Buchungen"), proofs: [{ amount: "3.412,20€", step: 0, sources: [0] }], checked: 1, breakdowns: 1, thinking: "", ...wrote },
      asked(5, "Und die Miete?", "2026-03-30T10:02:00Z"),
      { id: 6, role: "archive", ...said("Die Miete betrug 2026 bisher 7.800,00 €."), sources: [{ document: null, booking: 4, label: "Wohnbau Musterstadt eG · 03.03.2026" }], askedAt: "2026-03-30T10:02:05Z", steps: steps("Kategorie", "Miete, 2026", "2026 Ausgaben Miete und Wohnen: 7.800,00 € in 10 Buchungen"), proofs: [{ amount: "7.800,00€", step: 0, sources: [0] }], checked: 1, breakdowns: 1, thinking: "", ...wrote },
      asked(7, "Welche Rechnungen sind offen?", "2026-03-30T10:03:00Z"),
      { id: 8, role: "archive", text: `Offen sind zwei Rechnungen.\n${open.map((row) => row.join(" · ")).join("\n")}`, parts: [{ kind: "text", text: "Offen sind zwei Rechnungen." }, { kind: "table", columns: ["Rechnung", "Datum", "Betrag"], rows: open }], choices: [], sources: [{ document: 4, booking: null, label: "Rechnung Stadtwerke Musterstadt 2026-02" }, { document: 8, booking: null, label: "Rechnung Beispiel Reisen 2026-03" }], askedAt: "2026-03-30T10:03:04Z", steps: steps("Offene Rechnungen", "2026", "Stadtwerke Musterstadt: 85,00 €, überfällig. Beispiel Reisen: 312,00 €"), proofs: [{ amount: "85,00€", step: 0, sources: [0] }, { amount: "312,00€", step: 0, sources: [1] }], checked: 2, breakdowns: 0, thinking: "", ...wrote },
      asked(9, "Wie viel habe ich im Sommer ausgegeben?", "2026-09-02T10:00:00Z"),
      { id: 10, role: "archive", ...said("Von Juni bis August 2026 hast du 4.812,30 € ausgegeben, am meisten im Juli mit 1.906,40 €."), reading: { taken: "Sommer als Juni bis August 2026", offers: [{ label: "Juli bis September", question: "Und für Juli bis September 2026?" }, { label: "Sommer 2025", question: "Und für Juni bis August 2025?" }] }, sources: [], askedAt: "2026-09-02T10:00:04Z", steps: steps("Vergleich", "Sommer 2026", "06–08/2026: Ausgaben 4.812,30 €"), proofs: [{ amount: "4.812,30€", step: 0, sources: [] }, { amount: "1.906,40€", step: 0, sources: [] }], checked: 2, breakdowns: 0, thinking: "", ...wrote },
      asked(11, "Was ging an Beispiel Laden?", "2026-09-02T10:01:00Z"),
      { id: 12, role: "archive", ...said("„Beispiel Laden“ passt auf zwei Partner. Welchen Partner meinst du?"), choices: [choice("Beispiel Laden", "Lebensmittel", { count: 18, amount: "Ausgaben 412,30 €" }), choice("Beispiel Laden", "Drogerie", { count: 4, amount: "Ausgaben 61,20 €" })], choosing: "one", chosen: { picked: [0], other: "" }, sources: [], askedAt: "2026-09-02T10:01:02Z", steps: [], proofs: [], checked: 0, breakdowns: 0, thinking: "", ...wrote },
      { ...asked(13, "Gemeint: Beispiel Laden (Lebensmittel)", "2026-09-02T10:01:20Z"), replyTo: 12 },
      { id: 14, role: "archive", ...said("An Beispiel Laden (Lebensmittel) gingen 2026 bisher 412,30 € in 18 Buchungen."), sources: [], askedAt: "2026-09-02T10:01:25Z", steps: steps("Auswahl", "Beispiel Laden, 2026", "Beispiel Laden: 412,30 € in 18 Buchungen"), proofs: [{ amount: "412,30€", step: 0, sources: [] }], checked: 1, breakdowns: 0, thinking: "", ...wrote },
      asked(15, "Was hat mich das Auto letztes Jahr gekostet?", "2026-09-02T10:02:00Z"),
      { id: 16, role: "archive", ...said("Für das Auto gibt es keine eigene Kategorie. Was gehört dazu?"), choices: [choice("Kategorie Auto und Tanken", "", { count: 31, amount: "Ausgaben 1.420,80 €" }), choice("Muster Kfz-Versicherung", "in Versicherungen", { count: 1, amount: "Ausgaben 486,00 €" }), choice("Werkstatt Beispiel", "in Sonstige Ausgaben", { count: 2, amount: "Ausgaben 312,40 €" }), choice("Autohaus Muster, Kredit", "in Kredite", { count: 12, amount: "Ausgaben 2.880,00 €" })], choosing: "several", chosen: null, sources: [], askedAt: "2026-09-02T10:02:03Z", steps: [], proofs: [], checked: 0, breakdowns: 0, thinking: "", ...wrote },
    ];
    // A question back with one choice that the app wrote, still open.
    const energy = [
      asked(1, "Was ging an Beispiel Energie?", "2026-01-10T10:00:00Z"),
      { id: 2, role: "archive", ...said("„Beispiel Energie“ passt auf zwei Partner. Welchen Partner meinst du?"), choices: [choice("Beispiel Energie GmbH", "Strom", { count: 26, amount: "Ausgaben 1.152,00 €, Einnahmen 84,00 €" }), choice("Beispiel Energie Netz", "Netzentgelt", { count: 2, amount: "Ausgaben 96,00 €" })], choosing: "one", chosen: null, sources: [], askedAt: "2026-01-10T10:00:03Z", steps: [], proofs: [], checked: 0, breakdowns: 0, thinking: "", ...wrote },
    ];
    const chat = Number(args?.chat);
    const kept: Row[] = [...(chat === 3 ? energy : talk), ...((playedIn[chat] ?? []) as Row[])];
    return kept.map((row, at) => (row.choices.length > 0 ? { ...row, chosen: chosenOf(chat, row, kept.slice(at + 1)) } : row));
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
};
