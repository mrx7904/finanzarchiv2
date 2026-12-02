// Einstellungen in four steps (#165), rendered as the window gets it: the columns of each page per step, the list of
// pages with its groups and the dot of a problem, the pieces of a row, and Kategorien and Partner with the chosen entry
// in its editor. Every name here is invented.
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import type { ComponentProps } from "react";
import { CategoriesView } from "../money/Categories";
import type { Step } from "../ui";
import { EmptyPanel, Info, Page, ProblemLine, Row, StateWord } from "./Page";
import { PageList } from "./PageList";
import { PartiesView } from "./Parties";
import { PAGE_SECTIONS, frameOf, sectionColumns, type SectionPage } from "./steps";

const STEPS: Step[] = ["S", "M", "L", "XL"];
const nothing = () => undefined;

/** The marks `data-s` of the sections, per column of the page as it was rendered. */
function columnsOf(html: string): string[][] {
  return html
    .split('data-settings-column="')
    .slice(1)
    .map((column) => [...column.matchAll(/data-s="(\w+)"/g)].map((match) => match[1] ?? ""));
}

function renderPage(page: SectionPage, step: Step, keys: readonly string[] = PAGE_SECTIONS[page]): string {
  const sections = Object.fromEntries(keys.map((key) => [key, <i key={key} data-s={key} />]));
  return renderToStaticMarkup(<Page id={page} step={step} sections={sections as never} />);
}

describe("a page of sections at each step (#165)", () => {
  for (const page of Object.keys(PAGE_SECTIONS) as SectionPage[]) {
    it(`${page}: the step decides how many columns stand side by side and what stands in each`, () => {
      for (const step of STEPS) {
        const html = renderPage(page, step);
        expect(columnsOf(html)).toEqual(sectionColumns(page, step));
        expect(html).toContain(`repeat(${sectionColumns(page, step).length}, minmax(0, ${frameOf(step).column}px))`);
      }
      // One column at S, whatever the page.
      expect(columnsOf(renderPage(page, "S"))).toHaveLength(1);
    });
  }

  it("Archiv stands in three columns at XL and in two at M and L", () => {
    expect(columnsOf(renderPage("archiv", "M"))).toEqual([["ort", "papierkorb"], ["sicherungen"]]);
    expect(columnsOf(renderPage("archiv", "L"))).toEqual([["ort", "papierkorb"], ["sicherungen"]]);
    expect(columnsOf(renderPage("archiv", "XL"))).toEqual([["ort"], ["papierkorb"], ["sicherungen"]]);
  });

  it("Postfächer keeps one column at every step and leaves the right empty", () => {
    for (const step of STEPS) expect(columnsOf(renderPage("postfaecher", step))).toEqual([["postfaecher"]]);
  });

  it("a section that is not there leaves no empty column", () => {
    // Modell while it is ready has no "Einrichten", Ordner shows the files left out only when asked.
    expect(columnsOf(renderPage("modell", "M", ["modell", "lesen"]))).toEqual([["modell"], ["lesen"]]);
    expect(columnsOf(renderPage("ordner", "M", ["ordner", "downloads"]))).toEqual([["ordner"], ["downloads"]]);
    expect(columnsOf(renderPage("namen", "L", ["vorlagen"]))).toEqual([["vorlagen"]]);
  });

  it("puts the line of a problem over all columns, above them", () => {
    const html = renderToStaticMarkup(<Page id="ordner" step="M" problem={<ProblemLine text="Der Ordner ist nicht erreichbar." />} sections={{ ordner: <i data-s="ordner" />, downloads: <i data-s="downloads" /> }} />);
    expect(html).toContain("col-span-full");
    expect(html.indexOf("data-problem-line")).toBeLessThan(html.indexOf("data-settings-column"));
    expect(html.indexOf("data-problem-line")).toBeGreaterThan(-1);
    expect(renderPage("ordner", "M")).not.toContain("data-problem-line");
  });
});

describe("the list of pages", () => {
  const groupsOf = (html: string) =>
    html
      .split("data-page-group")
      .slice(1)
      .map((group) => [...group.matchAll(/truncate">([^<]+)<\/span>/g)].map((match) => match[1]));

  it("stands in three groups, each page with its name", () => {
    const html = renderToStaticMarkup(<PageList page="ordner" problems={new Set()} onPage={nothing} step="S" />);
    expect(groupsOf(html)).toEqual([
      ["Ordner", "Postfächer"],
      ["Modell", "Namen", "Kategorien", "Partner"],
      ["Archiv", "Hintergrund", "Darstellung", "Über"],
    ]);
    expect(html.match(/aria-current="page"/g)).toHaveLength(1);
    expect(html).not.toContain('aria-label="Problem"');
    // No figure and no state stands beside a page.
    expect(html).not.toMatch(/\d+ von \d+|bereit/);
  });

  it("carries the danger dot at a page with a problem and nowhere else", () => {
    const html = renderToStaticMarkup(<PageList page="modell" problems={new Set(["ordner", "postfaecher"] as const)} onPage={nothing} step="M" />);
    expect(html.match(/aria-label="Problem"/g)).toHaveLength(2);
    const buttons = html.split("<button").slice(1);
    expect(buttons.filter((button) => button.includes('aria-label="Problem"')).map((button) => /truncate">([^<]+)</.exec(button)?.[1])).toEqual(["Ordner", "Postfächer"]);
    expect(html.match(/bg-danger/g)).toHaveLength(2);
  });

  it("grows with the step: the height of an entry", () => {
    for (const step of STEPS) {
      const html = renderToStaticMarkup(<PageList page="ordner" problems={new Set()} onPage={nothing} step={step} />);
      expect(html.match(new RegExp(`height:${frameOf(step).navRow}px`, "g"))).toHaveLength(10);
    }
  });
});

describe("the pieces of a row", () => {
  it("a state that is fine is a gray word without a dot, a problem carries the danger dot and the reason", () => {
    const fine = renderToStaticMarkup(<StateWord state={{ problem: false, word: "wird beobachtet" }} />);
    expect(fine).toContain("wird beobachtet");
    expect(fine).toContain("text-fg-muted");
    expect(fine).not.toContain("bg-danger");
    expect(fine).not.toMatch(/bg-ok|bg-warn|text-ok/);
    const wrong = renderToStaticMarkup(<StateWord state={{ problem: true, word: "nicht beobachtet", why: "Der Ordner ist nicht erreichbar." }} />);
    expect(wrong).toContain("bg-danger");
    expect(wrong).toContain('title="Der Ordner ist nicht erreichbar."');
  });

  it("a row is a name and its control, with an i only where a word is not enough", () => {
    const plain = renderToStaticMarkup(<Row name="Adresse">http://127.0.0.1:11434</Row>);
    expect(plain).toContain("Adresse");
    expect(plain).toContain('title="http://127.0.0.1:11434"');
    expect(plain).not.toContain('role="img"');
    const explained = renderToStaticMarkup(
      <Row name="Arbeiter" info="So viele Dokumente liest das Archiv zugleich">
        <b>2</b>
      </Row>,
    );
    expect(explained).toContain('aria-label="So viele Dokumente liest das Archiv zugleich"');
    expect(renderToStaticMarkup(<Info text="Ohne Fenster" />)).toContain('tabindex="0"');
  });

  it("the line of a problem is neutral and carries its fix", () => {
    const html = renderToStaticMarkup(<ProblemLine text="Gmail hat die Anmeldung abgelehnt." action={<button type="button">Anmeldung prüfen</button>} />);
    expect(html).toContain("Gmail hat die Anmeldung abgelehnt.");
    expect(html).toContain("Anmeldung prüfen");
    expect(html).not.toMatch(/text-danger|bg-danger-soft/);
  });

  it("an empty list is its icon, its title and its button, without a sentence", () => {
    const html = renderToStaticMarkup(<EmptyPanel icon="mail" title="Noch kein Postfach" actions={<button type="button">Gmail hinzufügen …</button>} />);
    expect(html).toContain("data-empty");
    expect(html).toContain("Noch kein Postfach");
    expect(html).toContain("Gmail hinzufügen …");
    expect(html.match(/<p /g)).toHaveLength(1);
  });
});

/** The title of the row that is chosen in a list. */
const chosenRow = (html: string) => /aria-selected="true"[\s\S]*?title="([^"]+)"/.exec(html)?.[1];

describe("Kategorien: a list with the editor of the chosen one", () => {
  const categories = [
    { id: 1, name: "Lebensmittel", direction: "out" },
    { id: 2, name: "Strom und Gas", direction: "out" },
    { id: 3, name: "Gehalt", direction: "in" },
  ];
  const view = (props: Partial<ComponentProps<typeof CategoriesView>> = {}) =>
    renderToStaticMarkup(<CategoriesView categories={categories} unread={null} chosen={null} error={null} onChoose={nothing} onRetry={nothing} onRename={nothing} onRemove={nothing} onAdd={nothing} {...props} />);

  it("is a list in the groups Ausgaben and Einnahmen", () => {
    const html = view();
    expect(html).toContain('role="listbox" aria-label="Kategorien"');
    expect(html.match(/role="option"/g)).toHaveLength(3);
    expect(html.indexOf("Ausgaben")).toBeLessThan(html.indexOf("Einnahmen"));
    expect(html.indexOf("Strom und Gas")).toBeLessThan(html.indexOf("Einnahmen"));
    // No count of bookings, no share.
    expect(html).not.toMatch(/Buchung|Anteil|\d+ ·/);
  });

  it("shows the first category in the editor until one is chosen, then the chosen one", () => {
    const first = view();
    expect(chosenRow(first)).toBe("Lebensmittel");
    expect(first).toContain('value="Lebensmittel"');
    expect(first).toContain("Ausgabe<");
    const chosen = view({ chosen: 3 });
    expect(chosenRow(chosen)).toBe("Gehalt");
    expect(chosen.match(/aria-selected="true"/g)).toHaveLength(1);
    expect(chosen).toContain('value="Gehalt"');
    expect(chosen).toContain("Einnahme<");
    expect(chosen).toContain("Entfernen …");
  });

  it("says a refusal at the category it concerns only", () => {
    expect(view({ chosen: 2, error: { at: 2, text: "Diesen Namen gibt es schon." } })).toContain("Diesen Namen gibt es schon.");
    expect(view({ chosen: 3, error: { at: 2, text: "Diesen Namen gibt es schon." } })).not.toContain("Diesen Namen gibt es schon.");
    expect(view({ chosen: 3, error: { at: "add", text: "Der Name fehlt." } })).not.toContain("Der Name fehlt.");
  });

  it("the step decides the width of the list and the height of a row", () => {
    expect(view({ step: "S" })).toContain("minmax(200px, min(296px, 40%)) minmax(0, 780px)");
    expect(view({ step: "M" })).toContain("minmax(200px, min(560px, 40%)) minmax(0, 780px)");
    expect(view({ step: "L" })).toContain("minmax(200px, min(720px, 40%)) minmax(0, 900px)");
    expect(view({ step: "XL" })).toContain("minmax(200px, min(800px, 40%)) minmax(0, 1000px)");
    expect(view({ step: "S" })).toContain("--row-height:40px");
    expect(view({ step: "L" })).toContain("--row-height:60px");
    for (const step of STEPS) expect(view({ step }).match(/data-settings-column=/g)).toHaveLength(2);
  });

  it("without a category it is an empty state with its button, failing it says so with the way to try again", () => {
    const empty = view({ categories: [] });
    expect(empty).toContain("Noch keine Kategorien");
    expect(empty).toContain("Kategorie hinzufügen …");
    expect(empty).not.toContain('role="listbox"');
    expect(empty).not.toContain('value="');
    const failed = view({ categories: null, unread: "Das ließ sich nicht laden." });
    expect(failed).toContain("Das ließ sich nicht laden.");
    expect(failed).toContain("Erneut versuchen");
    expect(view({ categories: null })).not.toContain('role="option"');
  });
});

describe("Partner: a list with the editor of the chosen one", () => {
  const categories = [
    { id: 1, name: "Lebensmittel", direction: "out" },
    { id: 2, name: "Strom und Gas", direction: "out" },
  ];
  const parties = [
    { id: 1, name: "Beispiel Markt", category: 1, categoryBy: "owner", bookings: 42, documents: 3, spellings: ["BEISPIEL MARKT GMBH"] },
    { id: 2, name: "Beispiel Strom", category: 2, categoryBy: "model", bookings: 12, documents: 4, spellings: ["BSP STROM 4711", "Beispiel Strom GmbH"] },
    { id: 3, name: "Muster Kino", category: null, categoryBy: null, bookings: 7, documents: 0, spellings: ["MUSTER KINO"] },
  ];
  const spellings = [
    { id: 21, spelling: "BSP STROM 4711", bookings: 10, documents: 4 },
    { id: 22, spelling: "Beispiel Strom GmbH", bookings: 2, documents: 0 },
  ];
  const view = (props: Partial<ComponentProps<typeof PartiesView>> = {}) =>
    renderToStaticMarkup(
      <PartiesView
        parties={parties}
        shown={parties}
        selected={parties[1] ?? null}
        categories={categories}
        search=""
        onSearch={nothing}
        onChoose={nothing}
        unread={null}
        onRetry={nothing}
        failure={null}
        change={null}
        onUndo={nothing}
        spellings={spellings}
        spellingsFailure={null}
        onSpellingsRetry={nothing}
        onRename={nothing}
        onCategory={nothing}
        onMerge={nothing}
        onSplit={nothing}
        onBookings={nothing}
        {...props}
      />,
    );

  it("is a list of names with their category, the chosen one marked", () => {
    const html = view();
    expect(html).toContain('role="listbox" aria-label="Partner"');
    // The rows of the list, not the choices of the field "Kategorie" beside it.
    expect(html.split("data-settings-column=")[1]?.match(/role="option"/g)).toHaveLength(3);
    expect(chosenRow(html)).toBe("Beispiel Strom");
    expect(html).toContain("Ohne Kategorie");
    expect(html).toContain('placeholder="Name oder Schreibweise"');
  });

  it("shows no count of bookings or documents anywhere", () => {
    expect(view()).not.toMatch(/\d+ Buchung|\d+ Dokument|\d+ Partner/);
  });

  it("edits the chosen partner: its name, its category with who chose it, joining, its bookings and its spellings", () => {
    const html = view();
    for (const text of ["Umbenennen …", "Partner wählen …", "Zeigen", "Schreibweisen", "BSP STROM 4711", "Beispiel Strom GmbH", "vom Modell"]) expect(html).toContain(text);
    expect(html.match(/>Abtrennen</g)).toHaveLength(2);
    expect(html).not.toMatch(/<button[^>]*disabled=""[^>]*>Abtrennen/);
    const owner = view({ selected: parties[0] ?? null, spellings: [{ id: 11, spelling: "BEISPIEL MARKT GMBH", bookings: 42, documents: 3 }] });
    expect(owner).toContain("von dir");
    // The only spelling stays with its partner.
    expect(owner).toMatch(/<button[^>]*disabled=""[^>]*>Abtrennen/);
  });

  it("offers joining only while there is another partner, and the bookings only where the view can lead there", () => {
    expect(view()).not.toMatch(/<button[^>]*disabled=""[^>]*>Partner wählen/);
    expect(view({ onMerge: undefined })).toMatch(/<button[^>]*disabled=""[^>]*>Partner wählen/);
    expect(view({ onBookings: undefined })).not.toContain("Zeigen");
  });

  it("says what the last change did with the way back, and a refusal where the owner acted", () => {
    const html = view({ change: "BSP STROM 4711 abgetrennt", failure: "Das ließ sich nicht ändern." });
    expect(html).toContain("BSP STROM 4711 abgetrennt");
    expect(html).toContain("Rückgängig");
    expect(html).toContain("Das ließ sich nicht ändern.");
    expect(view()).not.toContain("Rückgängig");
  });

  it("the step decides the columns: the spellings under the editor at S and M, a column of their own from L on", () => {
    for (const step of ["S", "M"] as const) {
      const html = view({ step });
      const columns = html.split("data-settings-column=").slice(1);
      expect(columns).toHaveLength(2);
      expect(columns[1]).toContain("Umbenennen …");
      expect(columns[1]).toContain("Schreibweisen");
    }
    for (const step of ["L", "XL"] as const) {
      const html = view({ step });
      const columns = html.split("data-settings-column=").slice(1);
      expect(columns).toHaveLength(3);
      expect(columns[1]).toContain("Umbenennen …");
      expect(columns[1]).not.toContain("Schreibweisen");
      expect(columns[2]).toContain("Schreibweisen");
      expect(columns[2]).toContain("Abtrennen");
    }
    expect(view({ step: "M" })).toContain("minmax(200px, min(560px, 40%)) minmax(0, 780px)");
    expect(view({ step: "L" })).toContain("minmax(200px, min(720px, 40%)) minmax(0, 800px) minmax(0, 700px)");
    expect(view({ step: "XL" })).toContain("minmax(200px, min(840px, 40%)) minmax(0, 1000px) minmax(0, 1000px)");
  });

  it("is empty without a partner, says when the search leaves none, and shows no editor then", () => {
    const empty = view({ parties: [], shown: [], selected: null, spellings: null });
    expect(empty).toContain("Noch keine Partner");
    expect(empty).not.toContain("Umbenennen …");
    expect(empty.split("data-settings-column=").slice(1)).toHaveLength(2);
    const none = view({ shown: [], selected: null, search: "xyz" });
    expect(none).toContain("Kein Partner passt");
    expect(none).toContain("Suche leeren");
    const failed = view({ parties: null, shown: [], selected: null, unread: "Das ließ sich nicht laden." });
    expect(failed).toContain("Erneut versuchen");
  });
});
