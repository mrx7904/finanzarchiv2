import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { NOTHING_CHANGED } from "../bindings";
import { LastChange, LastChangeLine } from "./LastChange";

const byOwner = { change: 4, why: "Zuletzt geändert am 03.03.2026 von dir: Kategorie des Partners.", undoable: true };
const byRule = { change: 5, why: "Zuletzt geändert am 02.03.2026 von der App: Dokument gelesen und geprüft.", undoable: false };
const byChat = { change: 6, why: "Zuletzt geändert am 04.03.2026 vom Chat auf deinen Satz „Das ist Miete“: Kategorie des Partners.", undoable: true };

describe("Warum? with the last change", () => {
  it("names a change of the owner with its Rückgängig", () => {
    const html = renderToStaticMarkup(<LastChangeLine last={byOwner} busy={false} failure={null} onUndo={() => undefined} />);
    expect(html).toContain("von dir: Kategorie des Partners.");
    expect(html).toContain(">Rückgängig<");
  });

  it("names a rule of the app without a Rückgängig, as the rule would make it again", () => {
    const html = renderToStaticMarkup(<LastChangeLine last={byRule} busy={false} failure={null} onUndo={() => undefined} />);
    expect(html).toContain("von der App: Dokument gelesen und geprüft.");
    expect(html).not.toContain("Rückgängig");
  });

  it("names the chat with the owner's sentence", () => {
    const html = renderToStaticMarkup(<LastChangeLine last={byChat} busy={false} failure={null} onUndo={() => undefined} />);
    expect(html).toContain("vom Chat auf deinen Satz „Das ist Miete“");
    expect(html).toContain(">Rückgängig<");
  });

  it("shows why a Rückgängig was refused where it was asked", () => {
    const html = renderToStaticMarkup(<LastChangeLine last={byOwner} busy={false} failure="Eine spätere Änderung hat dieselben Zeilen geändert." onUndo={() => undefined} />);
    expect(html).toContain('role="alert"');
    expect(html).toContain("Eine spätere Änderung hat dieselben Zeilen geändert.");
    expect(renderToStaticMarkup(<LastChangeLine last={byOwner} busy={false} failure={NOTHING_CHANGED} onUndo={() => undefined} />)).toContain('role="status"');
  });

  it("shows nothing where the log holds no change", () => {
    expect(renderToStaticMarkup(<LastChange last={null} onUndone={() => undefined} />)).toBe("");
  });
});
