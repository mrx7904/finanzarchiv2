import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import type { ChatMessageRow } from "../bindings";
import { type TalkOf, talkOf } from "./Chat";
import { panesOf } from "./panes";
import { keptChoice, messagesOf } from "./useChat";

const nothing = () => undefined;
const question: ChatMessageRow = { id: 7, role: "owner", text: "Wohin ging die Miete?", sources: [], askedAt: "2026-02-01T10:00:00Z", steps: [], proofs: [], checked: 0, breakdowns: 0, thinking: "", parts: [{ kind: "text", text: "Wohin ging die Miete?" }], choices: [], model: "", inPlaceOf: null, way: { ms: 0, loadedMs: null, corrected: [], replaced: [], depth: null } };
const answer = (of: Partial<ChatMessageRow>): ChatMessageRow => ({ ...question, id: 8, role: "archive", ...of });
const rowsOf = (html: string) => html.match(/<tr[^>]*>.*?<\/tr>/g) ?? [];

const talk = (of: Partial<TalkOf>) =>
  renderToStaticMarkup(
    talkOf({
      messages: [],
      chosen: 2,
      starters: ["Was kostet die Miete?"],
      live: null,
      ask: { question: "", setQuestion: nothing, pending: null, pendingIn: null, askText: async () => undefined, stop: nothing, fresh: null },
      error: null,
      onRetry: nothing,
      modelMissing: null,
      scroller: nothing,
      range: "",
      setRange: nothing,
      depth: "fitting",
      setDepth: nothing,
      years: [],
      open: null,
      panes: panesOf("M"),
      step: "M",
      onBreakdown: nothing,
      onOpenDocument: nothing,
      onOpenBooking: nothing,
      onBookings: nothing,
      ...of,
    }),
  );

describe("the talk of a chat", () => {
  it("shows a talk only under the chat it was loaded for", () => {
    const loaded = { chat: 1, rows: [question] };
    expect(messagesOf(loaded, 2)).toBeNull();
    expect(messagesOf(loaded, 1)).toEqual([question]);
    expect(messagesOf(loaded, null)).toEqual([]);
    expect(messagesOf(null, 1)).toBeNull();
  });

  it("says that a talk could not be loaded with Erneut versuchen, and nothing else stands in it", () => {
    const html = talk({ messages: null, error: "Der Chat ließ sich nicht laden." });
    expect(html).toContain("Der Chat ließ sich nicht laden.");
    expect(html).toContain("Erneut versuchen");
    expect(html).not.toContain("Was möchtest du über dein Archiv wissen?");
    expect(html).not.toContain("Was kostet die Miete?");
  });

  it("puts back no Erneut versuchen under a talk that stands, where a question was refused", () => {
    const html = talk({ messages: [question], error: "Das Modell antwortet nicht." });
    expect(html).toContain("Wohin ging die Miete?");
    expect(html).toContain("Das Modell antwortet nicht.");
    expect(html).not.toContain("Erneut versuchen");
  });

  it("offers the depth of an answer beside the range, as kept with the chat", () => {
    // The label of a field, then the choice its closed field shows.
    const shown = (html: string) => [...html.matchAll(/-label"[^>]*>([^<]+)<\/span><button[^>]*role="combobox"[^>]*><span[^>]*>([^<]*)</g)].map((field) => `${field[1]}: ${field[2]}`);
    expect(shown(talk({ messages: [question], depth: "detailed" }))).toEqual(["Bereich: Ganzes Archiv", "Antwort: Ausführlich"]);
    expect(shown(talk({ messages: [question] }))).toContain("Antwort: Passend");
  });
});

describe("an answer in parts", () => {
  const sources = [{ document: 4, booking: null, label: "Rechnung Stadtwerke Musterstadt 2026-02" }, { document: 8, booking: null, label: "Rechnung Beispiel Reisen 2026-03" }];
  const parts: ChatMessageRow["parts"] = [
    { kind: "text", text: "Offen sind zwei Rechnungen." },
    { kind: "list", items: ["Stadtwerke Musterstadt", "Beispiel Reisen"] },
    { kind: "table", columns: ["Rechnung", "Betrag"], rows: [["Stadtwerke Musterstadt", "85,00 €"], ["Beispiel Reisen", "312,00 €"]] },
  ];
  const proofs = [{ amount: "85,00€", step: 0, sources: [0] }, { amount: "312,00€", step: null, sources: [1] }];

  it("draws a list as a list and a table as a table with its head", () => {
    const html = talk({ messages: [question, answer({ parts, sources, proofs })] });
    expect(html).toContain("<ul");
    expect(html.match(/<li[^>]*>/g)).toHaveLength(2);
    expect(html).toContain("<table");
    expect(html).toContain(">Rechnung</th>");
    expect(html).toContain(">Betrag</th>");
    expect(html).toContain(">85,00 €</td>");
  });

  it("sets the mark of a source in the row whose amount it proves", () => {
    const rows = rowsOf(talk({ messages: [question, answer({ parts, sources, proofs })] }));
    const stadtwerke = rows.find((row) => row.includes("85,00 €")) ?? "";
    const reisen = rows.find((row) => row.includes("312,00 €")) ?? "";
    expect(stadtwerke).toContain("Rechnung Stadtwerke Musterstadt 2026-02");
    expect(stadtwerke).not.toContain("Rechnung Beispiel Reisen 2026-03");
    expect(reisen).toContain("Rechnung Beispiel Reisen 2026-03");
  });

  /** A choice the model wrote: its label alone. */
  const byTheModel = (label: string) => ({ label, detail: "", count: null, amount: null, by: "model" as const, preselected: false });
  it("offers each choice of an answer that asks back as a button", () => {
    const html = talk({ messages: [question, answer({ ...partsOf("Meinst du die Kategorie Auto oder das Wort?"), choices: ["Die Kategorie Auto", "Das Wort Auto"].map(byTheModel) })] });
    expect(html).toMatch(/<button[^>]*>Die Kategorie Auto<\/button>/);
    expect(html).toMatch(/<button[^>]*>Das Wort Auto<\/button>/);
  });
});

function partsOf(text: string): Pick<ChatMessageRow, "text" | "parts"> {
  return { text, parts: [{ kind: "text", text }] };
}

describe("the model that wrote an answer", () => {
  const step = { tool: "Kategorie", asked: "Miete, 2026", chips: ["Miete", "2026"], found: "2026 Ausgaben Miete: 7.800,00 €", ms: 40, modelMs: 960, thinking: "", rows: [], count: 0, bookings: [] };

  it("stands in the line of its steps, with the chat's own model where the reader's answered in its place", () => {
    expect(talk({ messages: [question, answer({ steps: [step], model: "liest:12b" })] })).toContain(" · liest:12b");
    expect(talk({ messages: [question, answer({ steps: [step], model: "liest:12b", inPlaceOf: "fragt:9b" })] })).toContain("liest:12b statt fragt:9b, das Archiv las gerade");
  });

  it("stands alone only where the reader's answered in place of the chat's without a step", () => {
    expect(talk({ messages: [question, answer({ model: "liest:12b" })] })).not.toContain("liest:12b");
    expect(talk({ messages: [question, answer({ model: "liest:12b", inPlaceOf: "fragt:9b" })] })).toContain("liest:12b statt fragt:9b");
  });
});

describe("a choice of the field kept with its chat", () => {
  it("takes the first for a new chat and the one kept with a listed chat", () => {
    expect(keptChoice("brief", "detailed", "fitting", null)).toBe("fitting");
    expect(keptChoice("brief", "detailed", "fitting", 4)).toBe("detailed");
  });

  it("keeps the one shown while the chat a question just made is not listed yet", () => {
    expect(keptChoice("brief", undefined, "fitting", 4)).toBe("brief");
    expect(keptChoice("2025", undefined, "", 4)).toBe("2025");
  });
});
