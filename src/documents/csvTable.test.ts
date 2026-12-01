import { describe, expect, it } from "vitest";
import type { StatementTable } from "../bindings";
import { tableHead, tableRow } from "./csvTable";

// Invented, as every test datum of this public repository.
const table: StatementTable = {
  name: "Girokonto Beispiel",
  iban: "DE89 3704 0044 0532 0130 00",
  bank: "Beispielbank",
  from: "2026-01-01",
  to: "2026-01-31",
  closing: 105_000,
  rows: [
    { line: 10, day: "2026-01-20", otherSide: "Muster Bäckerei", kind: "Lastschrift", purpose: "Brot; Brötchen", cents: -2_000, balance: 105_000, booking: 7 },
    { line: 11, day: "2026-01-15", otherSide: null, kind: "Abschluss", purpose: "", cents: 123_456, balance: 107_000, booking: null },
  ],
};

describe("a statement exported as CSV (#102)", () => {
  it("heads the table with the account, its IBAN and bank, the period and the closing balance", () => {
    expect(tableHead(table)).toEqual({
      title: "Girokonto Beispiel",
      account: "DE89 3704 0044 0532 0130 00 · Beispielbank",
      period: "01.01.2026 bis 31.01.2026",
      closing: "Saldo am 31.01.2026: 1.050,00 €",
      count: "2 Buchungen",
    });
    expect(tableHead({ ...table, name: null, bank: null, rows: [] })).toMatchObject({ title: "Konto", account: "DE89 3704 0044 0532 0130 00", count: "0 Buchungen" });
  });

  it("writes money in with a plus and money out with a minus, the purpose under the other side", () => {
    expect(tableRow(table.rows[0]!)).toEqual({ day: "20.01.2026", who: "Muster Bäckerei", what: "Lastschrift · Brot; Brötchen", amount: "-20,00 €", balance: "1.050,00 €" });
    expect(tableRow(table.rows[1]!)).toEqual({ day: "15.01.2026", who: "Abschluss", what: "", amount: "+1.234,56 €", balance: "1.070,00 €" });
  });
});
