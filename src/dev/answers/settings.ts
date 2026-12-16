import { type Args } from "../mockArchive";

export const settingsAnswers: Record<string, (args: Args) => unknown> = {
  recheck_folders: () => settingsAnswers.list_folders?.({}),
  background_settings: () => ({ startWithComputer: false, keepRunning: false }),
  set_start_with_computer: () => null,
  set_keep_running: () => null,
  list_folders: () => [{ id: 1, path: "D:\\Beispiel\\Eingang", isInbox: true, problem: null, taken: 12, leftOut: 3, inCloud: 0 }],
  folder_left_out: () => [{ name: "Tabelle.xlsx", reason: "andere Art" }, { name: "Foto.heic", reason: "andere Art" }, { name: "Notizen.txt", reason: "andere Art" }],
  add_folder: () => ({ folders: [{ id: 1, path: "D:\\Beispiel\\Eingang", isInbox: true, problem: null, taken: 12, leftOut: 3, inCloud: 0 }], ask: { files: 10000, readable: 500 } }),
  add_folder_anyway: () => [{ id: 1, path: "D:\\Beispiel\\Eingang", isInbox: true, problem: null, taken: 12, leftOut: 3, inCloud: 0 }],
  downloads_state: () => ({ on: false, taken: 0, leftOut: 0, lying: 0 }),
  list_mailboxes: () => [],
  list_parties: () => [
    { id: 1, name: "Beispiel Markt", category: 1, categoryBy: "model", bookings: 42, documents: 3, spellings: ["BEISPIEL MARKT GMBH", "Beispiel-Markt Filiale 12"] },
    { id: 2, name: "Bäckerei Muster", category: null, categoryBy: null, bookings: 300, documents: 0, spellings: ["Muster Bäckerei"] },
    { id: 3, name: "Stadtwerke Musterstadt", category: null, categoryBy: null, bookings: 12, documents: 4, spellings: ["Stadtwerke Musterstadt GmbH"] },
  ],
  party_spellings: (args) => (args?.party === 1 ? [{ id: 11, spelling: "BEISPIEL MARKT GMBH", bookings: 40, documents: 3 }, { id: 12, spelling: "Beispiel-Markt Filiale 12", bookings: 2, documents: 0 }] : [{ id: 20, spelling: "Muster Bäckerei", bookings: 300, documents: 0 }]),
  rename_party: () => null,
  set_party_category: () => null,
  merge_parties: () => 7,
  split_spelling: () => 8,
  undo_party_change: () => null,
  // So many that the opened list of a category scrolls.
  list_categories: () =>
    ["Lebensmittel", "Miete und Wohnen", "Strom und Heizung", "Auto und Tanken", "Bus und Bahn", "Restaurant und Café", "Abos und Medien", "Telefon und Internet", "Versicherungen", "Kleidung", "Drogerie", "Gesundheit", "Sport", "Freizeit", "Reisen", "Geschenke", "Spenden", "Haushalt", "Garten", "Bücher", "Bildung", "Kinder", "Haustier", "Bargeld", "Gebühren", "Steuern", "Gehalt", "Erstattungen"].map((name, at) => ({ id: at + 1, name, direction: at < 26 ? "out" : "in" })),
  name_templates: () => ({ templates: [{ kind: "invoice", template: "", defaultTemplate: "Rechnung {absender} {monat}" }], placeholders: [{ name: "absender", meaning: "der Absender" }] }),
  archive_info: () => ({ folder: "C:\\Beispiel\\Finanzarchiv", parts: "finanzarchiv.db, Ordner „Archiv“ und „Sicherungen“", documents: 5, bookings: 120, accounts: 1, snapshots: [{ name: "finanzarchiv-20260302T080000Z-taeglich.db", takenAt: "2026-03-02T08:00:00Z", reason: "täglich" }], pdfProblem: null }),
  model_status: () => ({ name: "gemma4:12b-it-qat", address: "http://127.0.0.1:11434", reached: true, installed: true, problem: null, defaultName: "gemma4:12b-it-qat", waiting: 2, workers: 2, defaultWorkers: 2, mostWorkers: 4, withoutModel: false, chatName: "gemma4:12b-it-qat", chatOwn: false }),
  list_models: () => [{ name: "beispiel:1b", size: "812 MB", default: false }, { name: "gemma4:12b-it-qat", size: "8,1 GB", default: true }],
  choose_model: () => null,
  choose_chat_model: () => null,
  set_workers: () => null,
  set_without_model: () => null,
  recheck_model: () => null,
  reveal_export: () => null,
  trash_info: () => ({ files: 3, size: "1 MB" }),
  reveal_trash: () => null,
  empty_trash: () => 3,
};

const settingsParam = new URLSearchParams(window.location.search).get("view") === "settings";
/** Whether Einstellungen is the view shown: opened by the address, or reached by a click in the window. */
export const settingsView = () => settingsParam || document.querySelector("[data-settings]") !== null;
/** What the pages of Einstellungen read, and which of it is a list that can be empty. */
export const SETTINGS_READS = ["list_folders", "downloads_state", "list_mailboxes", "name_templates", "list_categories", "list_parties", "model_status", "list_models", "archive_info", "trash_info", "background_settings"];
export const SETTINGS_LISTS = ["list_folders", "list_mailboxes", "list_categories", "list_parties"];
/** Enough that the list of Einstellungen › Partner reaches the lower edge and scrolls. */
const SETTINGS_PARTIES = ["Beispiel Markt", "Bäckerei Muster", "Stadtwerke Musterstadt", ...["Beispiel", "Muster", "Probe", "Demo"].flatMap((first) => ["Buchhandlung", "Garten", "Kino", "Möbel", "Fitness", "Optik", "Apotheke", "Werkstatt"].map((second) => `${first} ${second}`))].map((name, at) => ({
  id: at + 1,
  name,
  category: at % 5 === 1 ? null : (at % 26) + 1,
  categoryBy: at % 5 === 1 ? null : at % 2 === 0 ? "model" : "owner",
  bookings: 0,
  documents: 0,
  spellings: [name.toUpperCase(), `${name} GmbH`],
}));
/**
 * In Einstellungen every page has something to show: a folder and a mailbox with a problem, so the dot of a problem
 * stands at both pages, in their rows and as the line at the top. Start keeps its answers.
 */
export const SETTINGS_ANSWERS: Record<string, (args: Args) => unknown> = {
  list_folders: () => [
    { id: 1, path: "D:\\Beispiel\\Eingang", isInbox: true, problem: null, taken: 12, leftOut: 3, inCloud: 0 },
    { id: 2, path: "D:\\Beispiel\\Belege", isInbox: false, problem: null, taken: 40, leftOut: 0, inCloud: 3 },
    { id: 3, path: "E:\\Beispiel\\Scans aus dem Arbeitszimmer\\Belege und Quittungen des laufenden Jahres", isInbox: false, problem: "Der Ordner ist nicht erreichbar.", taken: 1200, leftOut: 0, inCloud: 0 },
  ],
  recheck_folders: () => SETTINGS_ANSWERS.list_folders?.({}),
  downloads_state: () => ({ on: true, taken: 6, leftOut: 20, lying: 4 }),
  list_mailboxes: () => [
    { id: 1, address: "beispiel.postfach@example.com", checkedAt: "2026-11-30T08:00:00Z", problem: null, readAt: "2026-11-30T08:05:00Z", looked: 412, taken: 9 },
    { id: 2, address: "muster@example.com", checkedAt: "2026-11-30T08:00:00Z", problem: "Gmail hat die Anmeldung abgelehnt.", readAt: null, looked: 0, taken: 0 },
  ],
  test_mailbox: () => SETTINGS_ANSWERS.list_mailboxes?.({}),
  open_folder: () => null,
  set_downloads: (args) => ({ on: Boolean(args?.on), taken: 6, leftOut: 20, lying: args?.on ? 4 : 0 }),
  recheck_downloads: () => ({ on: true, taken: 10, leftOut: 20, lying: 0 }),
  add_category: () => settingsAnswers.list_categories?.({}),
  rename_category: () => settingsAnswers.list_categories?.({}),
  remove_category: () => settingsAnswers.list_categories?.({}),
  set_name_template: () => null,
  name_templates: () => ({
    templates: ["invoice", "receipt", "statement", "payslip", "payroll", "delivery", "notice", "contract"].map((kind) => ({ kind, template: "", defaultTemplate: kind === "statement" ? "{datum}_{absender}_Kontoauszug" : kind === "payslip" ? "{monat}_{absender}_Gehaltsabrechnung" : "{datum}_{absender}_{thema}" })),
    placeholders: [
      { name: "datum", meaning: "2026-03-14" },
      { name: "monat", meaning: "2026-03" },
      { name: "absender", meaning: "Beispiel Strom" },
      { name: "thema", meaning: "Abschlag März" },
      { name: "nummer", meaning: "RE-4711" },
      { name: "betrag", meaning: "84,20" },
    ],
  }),
  list_parties: () => SETTINGS_PARTIES,
  party_spellings: (args) => (SETTINGS_PARTIES.find((party) => party.id === args?.party)?.spellings ?? []).map((spelling, at) => ({ id: Number(args?.party) * 10 + at, spelling, bookings: 0, documents: 0 })),
};

