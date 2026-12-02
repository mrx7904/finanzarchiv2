import { describe, expect, it } from "vitest";
import type { Step } from "../ui";
import {
  PAGE_SECTIONS,
  categoryGroups,
  chosenOf,
  directionLabel,
  firstProblem,
  folderState,
  frameOf,
  lastSnapshot,
  listFrame,
  mailboxState,
  modelState,
  pageGroups,
  pdfState,
  problemPages,
  renamed,
  sectionColumns,
  settingsPages,
  type SectionPage,
} from "./steps";

const STEPS: Step[] = ["S", "M", "L", "XL"];

describe("the list of pages of Einstellungen (#165)", () => {
  it("has three groups that hold every page once, in the order of the list", () => {
    expect(pageGroups).toEqual([
      ["ordner", "postfaecher"],
      ["modell", "namen", "kategorien", "partner"],
      ["archiv", "hintergrund", "darstellung", "ueber"],
    ]);
    expect(pageGroups.flat()).toEqual(settingsPages.map((page) => page.id));
    expect(settingsPages.some((page) => page.label === "Überblick")).toBe(false);
  });

  it("gives every page an icon of its own", () => {
    expect(new Set(settingsPages.map((page) => page.icon)).size).toBe(settingsPages.length);
  });

  it("marks the pages with a problem and nothing else", () => {
    expect([...problemPages({})]).toEqual([]);
    expect([...problemPages({ folders: [{ problem: null }], mailboxes: [{ problem: null }], modelMissing: false })]).toEqual([]);
    expect([...problemPages({ folders: [{ problem: null }, { problem: "Der Ordner ist nicht erreichbar." }] })]).toEqual(["ordner"]);
    expect([...problemPages({ folders: [], mailboxes: [{ problem: "Gmail hat die Anmeldung abgelehnt." }], modelMissing: true })]).toEqual(["postfaecher", "modell"]);
  });
});

describe("the measures of the four steps", () => {
  it("are those the owner chose: the list of pages, the columns and their width", () => {
    expect(STEPS.map((step) => frameOf(step).nav)).toEqual([208, 272, 320, 320]);
    expect(STEPS.map((step) => frameOf(step).columns)).toEqual([1, 2, 2, 3]);
    expect(STEPS.slice(1).map((step) => frameOf(step).column)).toEqual([920, 1040, 1000]);
    expect(STEPS.map((step) => frameOf(step).row)).toEqual([46, 54, 60, 50]);
  });

  it("fit the room of the view at each reference size", () => {
    // The room of a view is the window less the sidebar of 232 px.
    const room: Record<Step, number> = { S: 1280 - 232, M: 2560 - 232, L: 3840 - 232, XL: 5120 - 232 };
    for (const step of STEPS.slice(1)) {
      const frame = frameOf(step);
      const needed = 2 * frame.pad[1] + frame.nav + frame.gap + frame.columns * frame.column + (frame.columns - 1) * frame.columnGap;
      expect(needed).toBeLessThanOrEqual(room[step]);
    }
    for (const step of STEPS) {
      for (const page of ["kategorien", "partner"] as const) {
        const frame = frameOf(step);
        const widths = listFrame(page, step);
        const columns = [widths.list, widths.editor, ...(widths.third === null ? [] : [widths.third])];
        const needed = 2 * frame.pad[1] + frame.nav + frame.gap + (step === "S" ? widths.list : columns.reduce((sum, width) => sum + width, 0)) + (columns.length - 1) * frame.columnGap;
        expect(needed).toBeLessThanOrEqual(room[step]);
      }
    }
  });

  it("give Kategorien and Partner a list of 560 px and an editor of 780 px at M, and Partner a third column from L on", () => {
    expect(listFrame("kategorien", "M")).toMatchObject({ list: 560, editor: 780, third: null });
    expect(listFrame("partner", "M")).toMatchObject({ list: 560, editor: 780, third: null });
    expect(listFrame("partner", "S").third).toBeNull();
    expect(listFrame("partner", "L").third).toBe(700);
    expect(listFrame("partner", "XL").third).toBe(1000);
    expect(STEPS.map((step) => listFrame("kategorien", step).third)).toEqual([null, null, null, null]);
  });
});

describe("the sections of a page in the columns of its step", () => {
  const expected: Record<SectionPage, Record<Step, string[][]>> = {
    ordner: {
      S: [["ordner", "ausgelassen", "downloads"]],
      M: [["ordner", "ausgelassen"], ["downloads"]],
      L: [["ordner", "ausgelassen"], ["downloads"]],
      XL: [["ordner", "ausgelassen"], ["downloads"]],
    },
    postfaecher: { S: [["postfaecher"]], M: [["postfaecher"]], L: [["postfaecher"]], XL: [["postfaecher"]] },
    modell: {
      S: [["modell", "lesen", "einrichten"]],
      M: [["modell", "einrichten"], ["lesen"]],
      L: [["modell", "einrichten"], ["lesen"]],
      XL: [["modell", "einrichten"], ["lesen"]],
    },
    namen: { S: [["vorlagen", "platzhalter"]], M: [["vorlagen"], ["platzhalter"]], L: [["vorlagen"], ["platzhalter"]], XL: [["vorlagen"], ["platzhalter"]] },
    archiv: {
      S: [["ort", "papierkorb", "sicherungen"]],
      M: [["ort", "papierkorb"], ["sicherungen"]],
      L: [["ort", "papierkorb"], ["sicherungen"]],
      XL: [["ort"], ["papierkorb"], ["sicherungen"]],
    },
    hintergrund: { S: [["start", "schliessen"]], M: [["start"], ["schliessen"]], L: [["start"], ["schliessen"]], XL: [["start"], ["schliessen"]] },
    darstellung: { S: [["farbschema", "groesse"]], M: [["farbschema"], ["groesse"]], L: [["farbschema"], ["groesse"]], XL: [["farbschema"], ["groesse"]] },
    ueber: {
      S: [["finanzarchiv", "tasten", "lizenzen"]],
      M: [["finanzarchiv", "lizenzen"], ["tasten"]],
      L: [["finanzarchiv", "lizenzen"], ["tasten"]],
      XL: [["finanzarchiv", "lizenzen"], ["tasten"]],
    },
  };

  for (const page of Object.keys(PAGE_SECTIONS) as SectionPage[]) {
    it(`${page}: the step decides the columns, and every section stands in exactly one`, () => {
      for (const step of STEPS) {
        const columns = sectionColumns(page, step);
        expect(columns).toEqual(expected[page][step]);
        expect([...columns.flat()].sort()).toEqual([...PAGE_SECTIONS[page]].sort());
        expect(columns.length).toBeLessThanOrEqual(frameOf(step).columns);
      }
    });
  }

  it("covers every page that is not a list with its editor", () => {
    const listed = [...Object.keys(PAGE_SECTIONS), "kategorien", "partner"].sort();
    expect(listed).toEqual(settingsPages.map((page) => page.id).sort());
  });
});

describe("the state of a setting in its row", () => {
  it("is a gray word while it is fine", () => {
    expect(folderState({ problem: null })).toEqual({ problem: false, word: "wird beobachtet" });
    expect(mailboxState({ problem: null, checkedAt: "2026-11-30T08:00:00Z" })).toEqual({ problem: false, word: "verbunden" });
    expect(mailboxState({ problem: null, checkedAt: null })).toEqual({ problem: false, word: "noch nicht geprüft" });
    expect(modelState({ installed: true, problem: null })).toEqual({ problem: false, word: "bereit" });
    expect(pdfState("bereit")).toEqual({ problem: false, word: "bereit" });
  });

  it("is a problem with the reason of the core where something is wrong", () => {
    expect(folderState({ problem: "Der Ordner ist nicht erreichbar." })).toEqual({ problem: true, word: "nicht beobachtet", why: "Der Ordner ist nicht erreichbar." });
    expect(mailboxState({ problem: "Gmail hat die Anmeldung abgelehnt.", checkedAt: "2026-11-30T08:00:00Z" })).toEqual({ problem: true, word: "nicht verbunden", why: "Gmail hat die Anmeldung abgelehnt." });
    expect(modelState({ installed: false, problem: "Ollama antwortet nicht." })).toEqual({ problem: true, word: "nicht bereit", why: "Ollama antwortet nicht." });
    expect(modelState({ installed: false }).why).toBe("Das lokale Modell antwortet nicht.");
    expect(pdfState("Die Bibliothek für PDFs fehlt.")).toEqual({ problem: true, word: "nicht bereit", why: "Die Bibliothek für PDFs fehlt." });
  });

  it("names the first problem of a page for the line at its top", () => {
    const rows = [
      { id: 1, problem: null },
      { id: 2, problem: "Der Ordner ist nicht erreichbar." },
      { id: 3, problem: "macOS erlaubt den Zugriff nicht." },
    ];
    expect(firstProblem(rows)?.id).toBe(2);
    expect(firstProblem(rows.slice(0, 1))).toBeNull();
    expect(firstProblem([])).toBeNull();
  });
});

describe("Archiv", () => {
  it("shows the newest snapshot only, whatever the order of the core", () => {
    expect(lastSnapshot([])).toBeNull();
    expect(lastSnapshot([{ takenAt: "2026-03-01T08:00:00Z" }, { takenAt: "2026-03-02T08:00:00Z" }, { takenAt: "2026-02-27T08:00:00Z" }])).toBe("2026-03-02T08:00:00Z");
  });
});

describe("Kategorien and Partner: choosing and editing", () => {
  const categories = [
    { id: 1, name: "Lebensmittel", direction: "out" },
    { id: 2, name: "Gehalt", direction: "in" },
    { id: 3, name: "Strom und Gas", direction: "out" },
  ];

  it("lists money out before money in, each under its head, and leaves out an empty group", () => {
    expect(categoryGroups(categories).map((group) => [group.title, group.rows.map((row) => row.name)])).toEqual([
      ["Ausgaben", ["Lebensmittel", "Strom und Gas"]],
      ["Einnahmen", ["Gehalt"]],
    ]);
    expect(categoryGroups(categories.filter((row) => row.direction === "out")).map((group) => group.title)).toEqual(["Ausgaben"]);
    expect(directionLabel("in")).toBe("Einnahme");
    expect(directionLabel("out")).toBe("Ausgabe");
  });

  it("shows the chosen entry, the first while none is chosen or the chosen one is gone", () => {
    expect(chosenOf(categories, 3)?.name).toBe("Strom und Gas");
    expect(chosenOf(categories, null)?.name).toBe("Lebensmittel");
    expect(chosenOf(categories, 99)?.name).toBe("Lebensmittel");
    expect(chosenOf([], 1)).toBeNull();
  });

  it("sends a new name only when it differs and is not empty", () => {
    expect(renamed("Strom und Gas", "Strom")).toBe("Strom");
    expect(renamed("Strom und Gas", "  Energie  ")).toBe("Energie");
    expect(renamed("Strom und Gas", "Strom und Gas")).toBeNull();
    expect(renamed("Strom und Gas", " Strom und Gas ")).toBeNull();
    expect(renamed("Strom und Gas", "   ")).toBeNull();
  });
});
