// Einstellungen in four steps (#165, knowledge/decision-views.md "Einstellungen in four steps (#164)"), pure and
// tested in steps.test.ts: the pages and their groups, the measures of each step, which section of a page stands in
// which column, and the one word of state a row carries. A larger step shows no more data, it gives the same settings
// calmer room.
import type { IconName, Step } from "../ui";

export type SettingsPageId = "ordner" | "postfaecher" | "modell" | "namen" | "kategorien" | "partner" | "archiv" | "hintergrund" | "darstellung" | "ueber";

/** The pages in the order of the list, with the words the owner may search them by (rule 22). */
export const settingsPages: { id: SettingsPageId; label: string; icon: IconName; words: string }[] = [
  { id: "ordner", label: "Ordner", icon: "folder", words: "Ordner beobachten, Eingang, Downloads" },
  { id: "postfaecher", label: "Postfächer", icon: "mail", words: "Gmail, Mail, E-Mail, Postfach, App-Passwort" },
  { id: "modell", label: "Modell", icon: "chip", words: "KI, Ollama, lokales Modell, Verbindung, Arbeiter" },
  { id: "namen", label: "Namen", icon: "nameField", words: "Namensvorlagen, Dateinamen, Umbenennen, Platzhalter" },
  { id: "kategorien", label: "Kategorien", icon: "tag", words: "Kategorie, Ausgaben, Einnahmen" },
  { id: "partner", label: "Partner", icon: "person", words: "Zahlungspartner, Empfänger, Schreibweisen, Zusammenführen" },
  { id: "archiv", label: "Archiv", icon: "archive", words: "Archivordner, Sicherungen, Speicherort, Papierkorb, Protokoll" },
  { id: "hintergrund", label: "Hintergrund", icon: "power", words: "Autostart, mit dem Computer starten, weiterlaufen, Tray, Menüleiste" },
  { id: "darstellung", label: "Darstellung", icon: "contrast", words: "Hell, Dunkel, Farbschema, Aussehen, Größe" },
  { id: "ueber", label: "Über", icon: "info", words: "Version, Lizenzen, Tasten, Tastenkürzel" },
];

/** The three groups of the list, parted by a gap and without a title: what comes in, how it is read and ordered, the archive and the window. */
export const pageGroups: SettingsPageId[][] = [
  ["ordner", "postfaecher"],
  ["modell", "namen", "kategorien", "partner"],
  ["archiv", "hintergrund", "darstellung", "ueber"],
];

/** The measures of one step in px, as the drafts `Einst13` to `Einst5K` give them. */
export type Frame = {
  /** The list of pages: its width, the height of an entry, the gap between two groups and the size of an icon. */
  nav: number;
  navRow: number;
  navGap: number;
  navIcon: number;
  /** The room around the view: above, at the sides, below. */
  pad: [number, number, number];
  /** Between the list of pages and the page. */
  gap: number;
  /** How many columns of sections stand side by side, and the greatest width of one. */
  columns: 1 | 2 | 3;
  column: number;
  columnGap: number;
  sectionGap: number;
  /** The least height of a row of a setting. */
  row: number;
};

const FRAMES: Record<Step, Frame> = {
  // S has one column of the page's width in the draft. It stops at the width of a column of M, so a wide window below
  // 1,800 px does not pull a name and its control apart.
  S: { nav: 208, navRow: 34, navGap: 14, navIcon: 16, pad: [16, 24, 24], gap: 24, columns: 1, column: 920, columnGap: 16, sectionGap: 18, row: 46 },
  M: { nav: 272, navRow: 40, navGap: 18, navIcon: 18, pad: [24, 32, 32], gap: 32, columns: 2, column: 920, columnGap: 32, sectionGap: 24, row: 54 },
  L: { nav: 320, navRow: 46, navGap: 22, navIcon: 20, pad: [32, 40, 40], gap: 40, columns: 2, column: 1040, columnGap: 40, sectionGap: 28, row: 60 },
  XL: { nav: 320, navRow: 38, navGap: 18, navIcon: 18, pad: [24, 40, 32], gap: 40, columns: 3, column: 1000, columnGap: 32, sectionGap: 24, row: 50 },
};

export function frameOf(step: Step): Frame {
  return FRAMES[step];
}

/** The sections of every page that is sections of rows, in the order of one column. */
export const PAGE_SECTIONS = {
  ordner: ["ordner", "ausgelassen", "downloads"],
  postfaecher: ["postfaecher"],
  modell: ["modell", "lesen", "einrichten"],
  namen: ["vorlagen", "platzhalter"],
  archiv: ["ort", "papierkorb", "sicherungen"],
  hintergrund: ["start", "schliessen"],
  darstellung: ["farbschema", "groesse"],
  ueber: ["finanzarchiv", "tasten", "lizenzen"],
} as const satisfies Partial<Record<SettingsPageId, readonly string[]>>;

export type SectionPage = keyof typeof PAGE_SECTIONS;
export type SectionOf<P extends SectionPage> = (typeof PAGE_SECTIONS)[P][number];

/** Where two or three columns fit and a page does not simply give each section its own. */
const SIDE_BY_SIDE: { [P in SectionPage]?: { two: SectionOf<P>[][]; three?: SectionOf<P>[][] } } = {
  // The files a folder left out show only when asked for and stay under the folders.
  ordner: { two: [["ordner", "ausgelassen"], ["downloads"]] },
  // "Einrichten" shows only while the model is missing and stays under the model it sets up.
  modell: { two: [["modell", "einrichten"], ["lesen"]] },
  archiv: { two: [["ort", "papierkorb"], ["sicherungen"]], three: [["ort"], ["papierkorb"], ["sicherungen"]] },
  // The long list of keys gets a column of its own, the licences stand under the version.
  ueber: { two: [["finanzarchiv", "lizenzen"], ["tasten"]] },
};

/** The columns of a page at a step, each the sections that stand in it from the top. */
export function sectionColumns<P extends SectionPage>(page: P, step: Step): SectionOf<P>[][] {
  const sections = [...(PAGE_SECTIONS[page] as readonly string[])] as SectionOf<P>[];
  const columns = frameOf(step).columns;
  if (columns === 1) return [sections];
  const placed = SIDE_BY_SIDE[page] as unknown as { two: SectionOf<P>[][]; three?: SectionOf<P>[][] } | undefined;
  if (placed) return columns === 3 && placed.three ? placed.three : placed.two;
  return sections.map((section) => [section]);
}

export type ListPage = "kategorien" | "partner";

/** A list with the editor of the chosen entry beside it: the widths of its columns and the height of a row of the list. */
export type ListFrame = { list: number; editor: number; third: number | null; row: number };

const LISTS: Record<ListPage, Record<Step, ListFrame>> = {
  kategorien: {
    S: { list: 296, editor: 780, third: null, row: 40 },
    M: { list: 560, editor: 780, third: null, row: 44 },
    L: { list: 720, editor: 900, third: null, row: 60 },
    XL: { list: 800, editor: 1000, third: null, row: 44 },
  },
  // From L on the spellings of the chosen partner are a column of their own.
  partner: {
    S: { list: 296, editor: 780, third: null, row: 56 },
    M: { list: 560, editor: 780, third: null, row: 56 },
    L: { list: 720, editor: 800, third: 700, row: 64 },
    XL: { list: 840, editor: 1000, third: 1000, row: 56 },
  },
};

export function listFrame(page: ListPage, step: Step): ListFrame {
  return LISTS[page][step];
}

/** What a row says of its setting: a gray word while it is fine, the danger dot with the word of a problem, and the reason of the core for the hover. */
export type RowState = { problem: boolean; word: string; why?: string };

export function folderState(folder: { problem?: string | null }): RowState {
  return folder.problem ? { problem: true, word: "nicht beobachtet", why: folder.problem } : { problem: false, word: "wird beobachtet" };
}

export function mailboxState(mailbox: { problem?: string | null; checkedAt?: string | null }): RowState {
  if (mailbox.problem) return { problem: true, word: "nicht verbunden", why: mailbox.problem };
  return { problem: false, word: mailbox.checkedAt ? "verbunden" : "noch nicht geprüft" };
}

export function modelState(status: { installed: boolean; problem?: string | null }): RowState {
  return status.installed ? { problem: false, word: "bereit" } : { problem: true, word: "nicht bereit", why: status.problem ?? "Das lokale Modell antwortet nicht." };
}

/** "bereit", or why PDFs are not read as the core says it. */
export function pdfState(pdf: string): RowState {
  return pdf === "bereit" ? { problem: false, word: pdf } : { problem: true, word: "nicht bereit", why: pdf };
}

/** The first problem among the rows of a page, for the one line at its top: whose it is and what the core says of it. */
export function firstProblem<T extends { problem?: string | null }>(rows: T[]): (T & { problem: string }) | null {
  return (rows.find((row) => Boolean(row.problem)) as (T & { problem: string }) | undefined) ?? null;
}

/** The pages that carry the danger dot in the list. A list that could not be read marks nothing, its page says so. */
export function problemPages(seen: { folders?: { problem?: string | null }[]; mailboxes?: { problem?: string | null }[]; modelMissing?: boolean }): Set<SettingsPageId> {
  const found = new Set<SettingsPageId>();
  if (seen.folders?.some((folder) => folder.problem)) found.add("ordner");
  if (seen.mailboxes?.some((mailbox) => mailbox.problem)) found.add("postfaecher");
  if (seen.modelMissing) found.add("modell");
  return found;
}

/** When the newest snapshot was written, UTC ISO 8601, `null` without one. Archiv shows this one and not the list. */
export function lastSnapshot(snapshots: { takenAt: string }[]): string | null {
  return snapshots.reduce<string | null>((newest, snapshot) => (newest === null || snapshot.takenAt > newest ? snapshot.takenAt : newest), null);
}

/** The categories as the list shows them: money out first, then money in, each under its head. */
export function categoryGroups<T extends { direction: string }>(categories: T[]): { title: string; rows: T[] }[] {
  return [
    { title: "Ausgaben", rows: categories.filter((category) => category.direction !== "in") },
    { title: "Einnahmen", rows: categories.filter((category) => category.direction === "in") },
  ].filter((group) => group.rows.length > 0);
}

/** "Ausgabe" or "Einnahme". */
export function directionLabel(direction: string): string {
  return direction === "in" ? "Einnahme" : "Ausgabe";
}

/** The entry the editor shows: the chosen one, else the first of the list, so no panel stands empty beside a list. */
export function chosenOf<T extends { id: number }>(rows: T[], chosen: number | null): T | null {
  return rows.find((row) => row.id === chosen) ?? rows[0] ?? null;
}

/** The name to send to the core after the field was left, `null` when nothing changed or the field is empty. */
export function renamed(before: string, draft: string): string | null {
  const name = draft.trim();
  return name === "" || name === before ? null : name;
}
