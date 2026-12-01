// The picture "Zusammenhang" (#73) as the window gets it: a card per thing reached by Tab, nothing for a thing alone.
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import type { Card, Line } from "./layout";
import { ColumnsPicture } from "./Picture";

const card = (key: string, kind: string, name: string): Card => ({ key, kind, name, day: null, amount: null });
const line = (from: string, to: string, undoLink: number | null = null): Line => ({ from, to, why: "Eine Regel des Archivs.", undoLink, undoMove: null });
const cards = [card("document:1", "Rechnung", "Rechnung Beispiel Musik 2026-03"), card("booking:3", "Buchung", "Beispiel Musik"), card("account:1", "Konto", "Girokonto")];
const lines = [line("document:1", "booking:3", 11), line("booking:3", "account:1")];

describe("the picture Zusammenhang", () => {
  it("draws every card as a button in its column, the full name as its title", () => {
    const html = renderToStaticMarkup(<ColumnsPicture cards={cards} lines={lines} onOpen={() => undefined} onUndo={() => undefined} />);
    expect(html.match(/<button type="button" title="/g)).toHaveLength(3);
    expect(html).toContain('aria-label="Dokumente"');
    expect(html).toContain('aria-label="Buchungen"');
    expect(html).toContain('title="Rechnung Beispiel Musik 2026-03"');
  });

  it("lists the joins of the first card as two names, the kind said once, with Warum? and Rückgängig", () => {
    const html = renderToStaticMarkup(<ColumnsPicture cards={cards} lines={lines} onOpen={() => undefined} onUndo={() => undefined} />);
    const list = html.slice(html.indexOf('aria-label="Verbindungen"'));
    expect(list).toContain(">Rechnung Beispiel Musik 2026-03<");
    expect(list).not.toContain("Rechnung Rechnung");
    expect(list).toContain('<span class="sr-only">mit</span>');
    expect(list).toContain(">Buchung Beispiel Musik<");
    expect(list).toContain("Warum?");
    expect(list).toContain("Rückgängig");
    // The line of the booking to its account is not a join of the first card.
    expect(list).not.toContain("Konto Girokonto");
  });

  it("shows only \"Nichts verknüpft\" for a thing alone", () => {
    expect(renderToStaticMarkup(<ColumnsPicture cards={[cards[0] as Card]} lines={[]} onOpen={() => undefined} />)).toBe('<p class="text-small text-fg-muted">Nichts verknüpft</p>');
  });
});
