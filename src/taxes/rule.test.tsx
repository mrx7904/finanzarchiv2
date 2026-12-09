import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import type { TaxCategoryRow, TaxRuleTally } from "../bindings";
import { RuleForm, type RuleFields, canSave, inputOf } from "./TaxRule";
import { RuleList } from "./TaxRules";

const categories: TaxCategoryRow[] = [{ key: "fortbildung", label: "Fortbildung und Studium", group: "Werbungskosten", elster: "Anlage N · Werbungskosten · Fortbildungskosten" }];
const fields: RuleFields = { party: "3", category: "fortbildung", shareText: "100", refunded: "2/3", from: "2023-10-01", until: "", withBookings: false };
const tally: TaxRuleTally = { found: 8, gross: { cents: 1152000, text: "11.520,00 €" }, taken: 4, counted: { cents: 192000, text: "1.920,00 €" }, leftOut: 1 };
const refusal = "„Bis“ liegt vor „Von“.";

describe("Alle von … für die Steuer", () => {
  it("shows how many lie in the period, their sum, what counts and how many are left out", () => {
    const html = renderToStaticMarkup(<RuleForm fields={fields} change={() => undefined} categories={categories} parties={null} tally={tally} failure={null} />);
    expect(html).toContain("8 · 11.520,00 €");
    expect(html).toContain("1.920,00 €");
    expect(html).toContain(">4<");
    expect(html).toContain("Ausgelassen, schon zugeordnet");
    expect(html).toContain(">1<");
  });

  it("refuses a bis before its von with the core's reason and cannot be saved", () => {
    const before = { ...fields, until: "2023-09-30" };
    const html = renderToStaticMarkup(<RuleForm fields={before} change={() => undefined} categories={categories} parties={null} tally={null} failure={refusal} />);
    expect(html).toContain(refusal);
    expect(html).not.toContain("data-tally");
    expect(canSave(before, undefined, null, refusal)).toBe(false);
    expect(canSave(fields, undefined, tally, null)).toBe(true);
  });

  it("hands the core the typed refund and the open end as they stand", () => {
    expect(inputOf(fields, undefined)).toEqual({ id: null, party: 3, category: "fortbildung", sharePercent: 100, refunded: "2/3", from: "2023-10-01", until: "", withBookings: false });
    expect(inputOf({ ...fields, party: "" }, undefined)).toBe("Bitte den Absender wählen.");
  });

  it("lists each rule with sender, category and period", () => {
    const html = renderToStaticMarkup(
      <RuleList rules={[{ id: 1, party: 3, partyName: "Beispiel Hochschule", category: "fortbildung", sharePercent: 100, refunded: "2/3", from: "2023-10-01", until: null, period: "ab 01.10.2023", withBookings: false, entries: 4 }]} categories={categories} onChange={() => undefined} onRemove={() => undefined} />,
    );
    expect(html).toContain("Beispiel Hochschule");
    expect(html).toContain("Fortbildung und Studium · ab 01.10.2023 · 4 Einträge");
  });
});
