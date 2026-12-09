import { describe, expect, it } from "vitest";
import { chatGroups, groupMarks, panesOf, partsWithMarks, sentencesWithMarks } from "./panes";

describe("the chat in four steps", () => {
  it("opens one thing at S, the talk and a window at M, both parts and the sources at L, two windows at XL", () => {
    expect(panesOf("S")).toEqual({ breakdown: "card", windows: 0, sources: false });
    expect(panesOf("M")).toEqual({ breakdown: "tabs", windows: 1, sources: false });
    expect(panesOf("L")).toEqual({ breakdown: "both", windows: 1, sources: true });
    expect(panesOf("XL")).toEqual({ breakdown: "both", windows: 2, sources: true });
  });

  it("groups the chats by their last question, the pinned first", () => {
    const now = new Date("2026-12-01T12:00:00Z");
    const chats = [
      { id: 1, pinned: false, lastAsked: "2026-12-01T09:00:00Z" },
      { id: 2, pinned: true, lastAsked: "2026-10-01T09:00:00Z" },
      { id: 3, pinned: false, lastAsked: "2026-11-28T09:00:00Z" },
      { id: 4, pinned: false, lastAsked: "2026-09-01T09:00:00Z" },
    ];
    expect(chatGroups(chats, now).map((entry) => [entry.group, entry.chats.map((chat) => chat.id)])).toEqual([
      ["Angeheftet", [2]],
      ["Heute", [1]],
      ["Letzte 7 Tage", [3]],
      ["Früher", [4]],
    ]);
    expect(chatGroups([], now)).toEqual([]);
  });

  it("sets each mark after the sentence whose amount it proves, the rest after the last", () => {
    const text = "Die Saiten kosteten 49,95 €. Im März kamen 2.594,40 € herein. Mehr fand ich nicht.";
    const marked = sentencesWithMarks(text, [{ amount: "49,95€", sources: [0] }, { amount: "2.594,40€", sources: [] }], 2);
    expect(marked.map((part) => part.marks)).toEqual([[0], [], [1]]);
    expect(marked.map((part) => part.text).join("")).toBe(text);
  });
});

describe("the marks of an answer in parts", () => {
  const proofs = [{ amount: "780,00€", sources: [0] }, { amount: "85,00€", sources: [1] }, { amount: "312,00€", sources: [2] }];

  it("sets each mark at the item and the row whose amount it proves and the unnamed sources after the last part", () => {
    const marked = partsWithMarks(
      [
        { kind: "text", text: "Offen sind zwei Rechnungen." },
        { kind: "list", items: ["Miete 780,00 €", "Sonst nichts"] },
        { kind: "table", columns: ["Rechnung", "Betrag"], rows: [["Stadtwerke", "85,00 €"], ["Beispiel Reisen", "−312,00 €"]] },
      ],
      proofs,
      4,
    );
    const [text, list, table] = marked.parts;
    expect(text?.kind === "text" && text.sentences.map((sentence) => sentence.marks)).toEqual([[]]);
    expect(list?.kind === "list" && list.items.map((item) => item.marks)).toEqual([[0], []]);
    expect(table?.kind === "table" && table.rows.map((row) => row.marks)).toEqual([[1], [2]]);
    expect(marked.rest).toEqual([3]);
  });

  it("sets the unnamed sources after the last sentence where the answer ends in text", () => {
    const marked = partsWithMarks([{ kind: "list", items: ["Miete 780,00 €"] }, { kind: "text", text: "Mehr fand ich nicht." }], proofs, 2);
    const last = marked.parts[1];
    expect(last?.kind === "text" && last.sentences.map((sentence) => sentence.marks)).toEqual([[1]]);
    expect(marked.rest).toEqual([]);
  });

  it("sets a column of amounts apart from a column of words", () => {
    const marked = partsWithMarks([{ kind: "table", columns: ["Monat", "Betrag"], rows: [["Januar", "1.689,00 €"], ["Februar", ""]] }], [], 0);
    expect(marked.parts[0]?.kind === "table" && marked.parts[0].amounts).toEqual([false, true]);
  });
});

describe("the marks of a sentence", () => {
  const sources = [{ document: 1, booking: null }, { document: null, booking: 7 }, { document: null, booking: 9 }, { document: 4, booking: null }];
  it("keeps each document alone and joins the bookings of a sentence into one mark", () => {
    expect(groupMarks([0, 1, 2, 3], sources)).toEqual([{ kind: "document", at: 0 }, { kind: "document", at: 3 }, { kind: "bookings", ats: [1, 2] }]);
  });
  it("leaves a single booking as itself and a sentence without sources without marks", () => {
    expect(groupMarks([1], sources)).toEqual([{ kind: "booking", at: 1 }]);
    expect(groupMarks([], sources)).toEqual([]);
  });
});

