// Einstellungen in four steps (knowledge/decision-views.md "Einstellungen in four steps"): the pages and their groups,
// the measures of each step, the sections of a page, and the one word of state a row carries. A larger step shows no
// more data, and every page is one column of its sections in the middle of the room.
import type { Direction } from "../bindings";
import type { IconName, Step } from "../ui";

export type SettingsPageId = "ordner" | "postfaecher" | "modell" | "namen" | "kategorien" | "partner" | "archiv" | "hintergrund" | "darstellung" | "ueber";

/** The pages in the order of the list, with the words the owner may search them by (rule 22 of knowledge/decision-views.md). */
export const settingsPages: { id: SettingsPageId; label: string; icon: IconName; words: string }[] = [
  { id: "ordner", label: "Ordner", icon: "folder", words: "Ordner beobachten, Eingang, Downloads" },
  { id: "postfaecher", label: "Postfächer", icon: "mail", words: "Gmail, Mail, E-Mail, Postfach, App-Passwort" },
  { id: "modell", label: "Modell", icon: "chip", words: "KI, Ollama, lokales Modell, Verbindung, Arbeiter" },
  { id: "namen", label: "Namen", icon: "nameField", words: "Namensvorlagen, Dateinamen, Umbenennen, Platzhalter" },
  { id: "kategorien", label: "Kategorien", icon: "tag", words: "Kategorie, Ausgaben, Einnahmen" },
  { id: "partner", label: "Partner", icon: "person", words: "Zahlungspartner, Empfänger, Schreibweisen, Zusammenführen" },
  { id: "archiv", label: "Archiv", icon: "archive", words: "Archivordner, Sicherungen, Speicherort, Papierkorb, Protokoll" },
  { id: "hintergrund", label: "Hintergrund", icon: "power", words: "Autostart, mit dem Computer starten, weiterlaufen, Tray, Menüleiste" },
  { id: "darstellung", label: "Darstellung", icon: "contrast", words: "Hell, Dunkel, Farbschema, Aussehen, Größe, Töne, Klang" },
  { id: "ueber", label: "Über", icon: "info", words: "Version, Lizenzen, Tasten, Tastenkürzel" },
];

/** The three groups of the list, parted by a gap and without a title: what comes in, how it is read and ordered, the archive and the window. */
export const pageGroups: SettingsPageId[][] = [
  ["ordner", "postfaecher"],
  ["modell", "namen", "kategorien", "partner"],
  ["archiv", "hintergrund", "darstellung", "ueber"],
];

/** The measures of one step in px. */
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
  /** The greatest width of the one column of sections, which stands in the middle of the room. */
  column: number;
  columnGap: number;
  sectionGap: number;
  /** The least height of a row of a setting. */
  row: number;
};

const FRAMES: Record<Step, Frame> = {
  S: { nav: 208, navRow: 34, navGap: 14, navIcon: 16, pad: [16, 24, 24], gap: 24, column: 760, columnGap: 16, sectionGap: 18, row: 46 },
  M: { nav: 272, navRow: 40, navGap: 18, navIcon: 18, pad: [24, 32, 32], gap: 32, column: 880, columnGap: 32, sectionGap: 24, row: 54 },
  L: { nav: 320, navRow: 46, navGap: 22, navIcon: 20, pad: [32, 40, 40], gap: 40, column: 1040, columnGap: 40, sectionGap: 28, row: 60 },
  XL: { nav: 320, navRow: 38, navGap: 18, navIcon: 18, pad: [24, 40, 32], gap: 40, column: 960, columnGap: 32, sectionGap: 24, row: 50 },
};

export function frameOf(step: Step): Frame {
  return FRAMES[step];
}

/** The sections of every page that is sections of rows, in the order of one column. The tests of the pages read it whole. */
export const PAGE_SECTIONS = {
  ordner: ["ordner", "ausgelassen", "downloads"],
  postfaecher: ["postfaecher"],
  modell: ["modell", "lesen", "einrichten"],
  namen: ["vorlagen", "platzhalter"],
  archiv: ["ort", "papierkorb", "sicherungen"],
  hintergrund: ["start", "schliessen"],
  darstellung: ["farbschema", "groesse", "toene"],
  ueber: ["finanzarchiv", "tasten", "lizenzen"],
} as const satisfies Partial<Record<SettingsPageId, readonly string[]>>;

export type SectionPage = keyof typeof PAGE_SECTIONS;
export type SectionOf<P extends SectionPage> = (typeof PAGE_SECTIONS)[P][number];


/** The sections of a page from the top, one under the other at every step. */
export function sectionsOf<P extends SectionPage>(page: P): SectionOf<P>[] {
  return [...(PAGE_SECTIONS[page] as readonly string[])] as SectionOf<P>[];
}

export type ListPage = "kategorien" | "partner";

/** A list with the editor of the chosen entry beside it, both in the middle of the room: their widths and the height of a row of the list. */
export type ListFrame = { list: number; editor: number; row: number };

const LISTS: Record<ListPage, Record<Step, ListFrame>> = {
  kategorien: {
    S: { list: 360, editor: 640, row: 40 },
    M: { list: 520, editor: 800, row: 44 },
    L: { list: 600, editor: 920, row: 60 },
    XL: { list: 560, editor: 860, row: 44 },
  },
  partner: {
    S: { list: 360, editor: 640, row: 56 },
    M: { list: 520, editor: 800, row: 56 },
    L: { list: 600, editor: 920, row: 64 },
    XL: { list: 560, editor: 860, row: 56 },
  },
};

export function listFrame(page: ListPage, step: Step): ListFrame {
  return LISTS[page][step];
}

/** What a row says of its setting: a gray word while it is fine, the danger dot with the word of a problem, and the reason of the core for the hover. */
export type RowState = { problem: boolean; word: string; why?: string };

export function folderState(folder: { problem?: string | null; inCloud: number }): RowState {
  if (folder.problem) return { problem: true, word: "nicht beobachtet", why: folder.problem };
  if (folder.inCloud > 0) return { problem: false, word: folder.inCloud === 1 ? "1 Datei lädt aus der Cloud" : `${folder.inCloud.toLocaleString("de-DE")} Dateien laden aus der Cloud` };
  return { problem: false, word: "wird beobachtet" };
}

export function mailboxState(mailbox: { problem?: string | null; checkedAt?: string | null }): RowState {
  if (mailbox.problem) return { problem: true, word: "nicht verbunden", why: mailbox.problem };
  return { problem: false, word: mailbox.checkedAt ? "verbunden" : "noch nicht geprüft" };
}

export function modelState(status: { installed: boolean; problem?: string | null }): RowState {
  return status.installed ? { problem: false, word: "bereit" } : { problem: true, word: "nicht bereit", why: status.problem ?? "Das lokale Modell antwortet nicht." };
}

/** `problem` is why PDFs are not read as the core says it, none while they are. */
export function pdfState(problem: string | null | undefined): RowState {
  return problem ? { problem: true, word: "nicht bereit", why: problem } : { problem: false, word: "bereit" };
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
export function categoryGroups<T extends { direction: Direction }>(categories: T[]): { title: string; rows: T[] }[] {
  return [
    { title: "Ausgaben", rows: categories.filter((category) => category.direction !== "in") },
    { title: "Einnahmen", rows: categories.filter((category) => category.direction === "in") },
  ].filter((group) => group.rows.length > 0);
}

const DIRECTION_WORDS: Record<Direction, string> = { out: "Ausgabe", in: "Einnahme" };

export function directionLabel(direction: Direction): string {
  return DIRECTION_WORDS[direction];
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
