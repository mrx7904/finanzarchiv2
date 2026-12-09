import { type Args } from "../mockArchive";

export const chatAnswers: Record<string, (args: Args) => unknown> = {
  // A chat of four questions, two of which made an "Aufstellung", and an older one pinned.
  list_chats: () => [
    { id: 1, title: "Was habe ich im März ausgegeben?", createdAt: "2026-03-30T10:00:00Z", pinned: false, range: 2026, lastAsked: new Date().toISOString() },
    { id: 2, title: "Wohin ging die Miete?", createdAt: "2026-02-01T10:00:00Z", pinned: true, range: null, lastAsked: "2026-02-01T10:00:00Z" },
    { id: 3, title: "Gitarrensaiten", createdAt: "2026-01-10T10:00:00Z", pinned: false, range: null, lastAsked: "2026-01-10T10:00:00Z" },
  ],
  chat_messages: () => {
    const steps = (tool: string, asked: string, found: string) => [{ tool, asked, found, ms: 40, modelMs: 3160 }];
    return [
      { id: 1, role: "owner", text: "Was habe ich im März ausgegeben?", sources: [], askedAt: "2026-03-30T10:00:00Z", steps: [], proofs: [], checked: 0, breakdowns: 0, thinking: "" },
      { id: 2, role: "archive", text: "Im März 2026 hast du 1.689,00 € ausgegeben. Am meisten ging für Miete und Wohnen weg, 780,00 €.", sources: [{ document: 1, booking: null, label: "Rechnung Beispiel Musik 2026-03" }, { document: null, booking: 4, label: "Wohnbau Musterstadt eG · 03.03.2026" }], askedAt: "2026-03-30T10:00:05Z", steps: steps("Einnahmen und Ausgaben", "2026, 03", "03/2026: Einnahmen 2.594,40 €, Ausgaben 1.689,00 €"), proofs: [{ amount: "1.689,00€", step: 0, sources: [0] }, { amount: "780,00€", step: 0, sources: [1] }], checked: 2, breakdowns: 0, thinking: "" },
      { id: 3, role: "owner", text: "Und für Lebensmittel im ganzen Jahr?", sources: [], askedAt: "2026-03-30T10:01:00Z", steps: [], proofs: [], checked: 0, breakdowns: 0, thinking: "" },
      { id: 4, role: "archive", text: "Für Lebensmittel gingen 2026 bisher 3.412,20 € weg.", sources: [{ document: null, booking: 2, label: "Beispiel Markt · 25.03.2026" }], askedAt: "2026-03-30T10:01:06Z", steps: steps("Kategorie", "Lebensmittel, 2026", "2026 Ausgaben Lebensmittel: 3.412,20 € in 40 Buchungen"), proofs: [{ amount: "3.412,20€", step: 0, sources: [0] }], checked: 1, breakdowns: 1, thinking: "" },
      { id: 5, role: "owner", text: "Und die Miete?", sources: [], askedAt: "2026-03-30T10:02:00Z", steps: [], proofs: [], checked: 0, breakdowns: 0, thinking: "" },
      { id: 6, role: "archive", text: "Die Miete betrug 2026 bisher 7.800,00 €.", sources: [{ document: null, booking: 4, label: "Wohnbau Musterstadt eG · 03.03.2026" }], askedAt: "2026-03-30T10:02:05Z", steps: steps("Kategorie", "Miete, 2026", "2026 Ausgaben Miete und Wohnen: 7.800,00 € in 10 Buchungen"), proofs: [{ amount: "7.800,00€", step: 0, sources: [0] }], checked: 1, breakdowns: 1, thinking: "" },
      { id: 7, role: "owner", text: "Welche Rechnungen sind offen?", sources: [], askedAt: "2026-03-30T10:03:00Z", steps: [], proofs: [], checked: 0, breakdowns: 0, thinking: "" },
      { id: 8, role: "archive", text: "Offen ist die Rechnung der Stadtwerke über 85,00 €.", sources: [{ document: 4, booking: null, label: "Rechnung Stadtwerke Musterstadt 2026-02" }], askedAt: "2026-03-30T10:03:04Z", steps: steps("Offene Rechnungen", "2026", "Stadtwerke Musterstadt: 85,00 €, überfällig"), proofs: [{ amount: "85,00€", step: 0, sources: [0] }], checked: 1, breakdowns: 0, thinking: "" },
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
};
