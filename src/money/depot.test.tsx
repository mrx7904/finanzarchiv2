import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import type { AccountRow } from "../bindings";
import { ADD_VALUE, Figures, TakeBack } from "./Depot";

type DepotFigures = NonNullable<AccountRow["depot"]>;
const empty: DepotFigures = { paidIn: "0,00 €", values: [], deposits: [], gain: null, gainSince: null, lastChange: null };
const valued: DepotFigures = { ...empty, paidIn: "300,00 €", values: [{ day: "2026-10-31", cents: 191430, text: "1.914,30 €" }] };

describe("the figures of a depot", () => {
  it("offer a new value beside the newest one, before any proposed deposit", () => {
    const html = renderToStaticMarkup(<Figures depot={valued} onAdd={() => undefined} />);
    expect(html).toContain("Wert am 31.10.2026");
    expect(html.indexOf(ADD_VALUE)).toBeGreaterThan(html.indexOf("1.914,30 €"));
  });

  it("offer the first value where the depot has none", () => {
    const html = renderToStaticMarkup(<Figures depot={empty} onAdd={() => undefined} />);
    expect(html).toContain("noch keiner");
    expect(html).toContain(ADD_VALUE);
  });
});

describe("the answer just given to a proposed deposit", () => {
  it("names a move and a Nein apart, each with its Rückgängig", () => {
    const moved = renderToStaticMarkup(<TakeBack answered={{ payee: "Beispiel Fonds", pair: 4 }} onUndo={() => undefined} />);
    const declined = renderToStaticMarkup(<TakeBack answered={{ payee: "Beispiel Fonds", declined: 901 }} onUndo={() => undefined} />);
    expect(moved).toContain("Beispiel Fonds umgebucht");
    expect(declined).toContain("Beispiel Fonds keine Einzahlung");
    expect(moved).toContain("Rückgängig");
    expect(declined).toContain("Rückgängig");
  });
});
