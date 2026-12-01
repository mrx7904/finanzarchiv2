import { describe, expect, it } from "vitest";
import { type Card, type Line, cardName, columns, folded, lineWords } from "./layout";

const card = (key: string, kind: string, name: string): Card => ({ key, kind, name, day: null, amount: null });
const line = (from: string, to: string): Line => ({ from, to, why: "Eine Regel des Archivs.", undoLink: null, undoMove: null });

const cards = [card("document:1", "Rechnung", "Beispiel Musik"), card("document:2", "Zahlungsbeleg", "PayPal"), card("booking:7", "Buchung", "PayPal Europe"), card("account:1", "Konto", "Girokonto"), card("party:3", "Partner", "Beispiel Musik")];
const lines = [line("document:1", "document:2"), line("document:1", "booking:7"), line("booking:7", "account:1"), line("document:1", "party:3")];

describe("the picture Zusammenhang (#73)", () => {
  it("puts documents, bookings and the rest in their columns", () => {
    expect(columns(cards).map((column) => [column.title, column.cards.length])).toEqual([
      ["Dokumente", 2],
      ["Buchungen", 1],
      ["Konto, Partner, Steuer", 2],
    ]);
  });

  it("folds more than 12 of a kind", () => {
    const many = Array.from({ length: 15 }, (_, at) => card(`booking:${at}`, "Buchung", `B${at}`));
    expect(folded(many, false)).toMatchObject({ more: 3 });
    expect(folded(many, false).shown.length).toBe(12);
    expect(folded(many, true).more).toBe(0);
  });

  it("reads a line as words", () => {
    expect(lineWords(lines[1] as Line, cards)).toBe("Rechnung Beispiel Musik mit Buchung PayPal Europe");
  });

  it("says the kind once where the name already starts with it", () => {
    expect(cardName(card("document:9", "Rechnung", "Rechnung Beispiel Musik 2026-03"))).toBe("Rechnung Beispiel Musik 2026-03");
    expect(cardName(card("account:1", "Konto", "Girokonto"))).toBe("Konto Girokonto");
  });
});
