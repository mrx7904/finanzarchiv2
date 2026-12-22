// The tables the check of the views holds the window to: sizes, steps, blocks and words.
import { readFileSync } from "node:fs";

/** The sizes of the window and the step each gives with the sidebar shown, at the size Mittel (knowledge/decision-views.md). */
export const SIZES = [
  [960, 600, "S"],
  [1440, 900, "S"],
  [1280, 832, "S"],
  [1470, 956, "S"],
  [1710, 1112, "S"],
  [1920, 1080, "S"],
  [2560, 1440, "M"],
  [3440, 1440, "M"],
  [3840, 2160, "L"],
  [5120, 1440, "XL"],
];
/** The reference size of each step in the drafts (docs/entwurf-layout/). */
export const REFERENCES = ["1280×832", "2560×1440", "3840×2160", "5120×1440"];
/** The pixels of a token of tokens.css, null when it is missing. */
export function tokenPixels(css, name) {
  const found = new RegExp(`(?<![\\w-])${name}:\\s*(\\d+)px`).exec(css);
  return found ? Number(found[1]) : null;
}
const tokensCss = readFileSync(new URL("../../src/ui/tokens.css", import.meta.url), "utf8");
/** The greatest width of a row, read from tokens.css so there is one number. */
const ROW_TOKENS = { list: "--row-most", table: "--table-row-most" };
export const ROW_MOST = Object.fromEntries(Object.entries(ROW_TOKENS).map(([row, token]) => [row, tokenPixels(tokensCss, token)]));
/** The tokens of the row width that tokens.css lacks: the rules of the row width cannot run without them. */
export const MISSING_TOKENS = Object.values(ROW_TOKENS).filter((token) => tokenPixels(tokensCss, token) === null);
/** The kinds of chart that draw an amount and so need an axis (src/ui/Charts.tsx). */
export const AMOUNT_CHARTS = ["stacked", "paired", "line", "grid", "bridge", "days"];
/** The colors a chart may show: the ramp, the three states, and the panel with its lines, its hover and its choice. */
export const CHART_COLORS = ["--cat-1", "--cat-2", "--cat-3", "--cat-4", "--cat-5", "--cat-6", "--ok", "--warn", "--danger", "--surface", "--line", "--line-strong", "--hover", "--selected"];
/** The blocks a view built in steps shows at the reference size of each step, as knowledge/decision-views.md gives them. */
export const BLOCKS = {
  // An invoice of one page that was paid: a document of two pages and a waiting one are opened beside it.
  "view=documents&focus=1": {
    S: ["list", "page", "values"],
    M: ["list", "page", "values", "together", "sender"],
    L: ["strip", "list", "page", "values", "together", "sender", "text"],
    XL: ["list", "page", "values", "together", "sender", "text"],
  },
  // A chat of seven questions, two of which made an "Aufstellung", one asked back and answered, the last asked back
  // with several choices: what stands open beside the talk.
  "view=chat&chat=1": {
    S: [],
    M: ["breakdown"],
    L: ["breakdown", "sources"],
    XL: ["breakdown", "sources"],
  },
  // Four accounts, one differs, one misses a quarter, one is kept without statements.
  "view=accounts": {
    S: ["accounts", "statements"],
    M: ["accounts", "lacking", "statements"],
    L: ["accounts", "lacking", "statements", "why", "moves"],
    XL: ["accounts", "lacking", "statements", "why", "moves"],
  },
  // The depot chosen: its values and its proposed deposits stand where the statements of an account stand, and no
  // statement of it differs.
  "view=accounts&account=6": {
    S: ["accounts", "statements"],
    M: ["accounts", "lacking", "statements"],
    L: ["accounts", "lacking", "statements", "moves"],
    XL: ["accounts", "lacking", "statements", "moves"],
  },
  // A year of nine sections with the two lump sums and eleven documents.
  "view=taxes": {
    S: ["sections", "bar", "section", "counts"],
    M: ["sections", "notes", "year", "document", "profile", "months"],
    L: ["sections", "notes", "year", "byday", "beside", "document", "profile", "months"],
    XL: ["sections", "notes", "year", "byday", "beside", "document", "profile", "months"],
  },
  "view=start": {
    S: ["waits", "line", "days"],
    M: ["figures", "waits", "line"],
    L: ["figures", "waits", "line"],
    XL: ["figures", "waits", "line"],
  },
  "view=evaluations": {
    S: ["figures", "months", "wofuer", "balance", "recurring", "notable"],
    M: ["figures", "months", "wofuer", "balance", "salary", "recurring", "notable"],
    L: ["figures", "weeks", "grid", "bridge", "wofuer", "payees", "balance", "salary", "recurring", "notable"],
    XL: ["figures", "weeks", "grid", "bridge", "wofuer", "payees", "balance", "salary", "recurring", "notable", "years", "categoryYears", "history"],
  },
};
export const ACCOUNT_MONTHS = { "view=accounts": { S: 12, M: 24, L: 60, XL: 60 }, "view=accounts&account=6": { S: 12, M: 24, L: 60, XL: 60 } };
/** The lanes of the line of time of Start at the reference size of each step. */
export const LANES = { "view=start": { S: [], M: ["payments", "documents"], L: ["payments", "documents", "spending"], XL: ["payments", "documents", "spending"] } };
/**
 * The months side by side of "Umsätze" at the reference size of each step, and the greatest width of the rows of a
 * month that stands as a column. The one list of S holds its rows to `--row-most` as every list does.
 */
export const COLUMNS = { "view=accounts&bookings=all": { S: 1, M: 3, L: 4, XL: 6 } };
export const MONTH_ROW_MOST = 760;
/** The drag: these views, the row chosen in each (-1 for none), from 1,280 to 5,120 px and back. */
export const DRAG = { from: 1280, to: 5120, by: 40, height: 1440, views: [["view=documents", 2], ["view=accounts&bookings=all", 2], ["view=accounts&recurring", 1], ["view=review", 0], ["view=evaluations", -1]] };
export const THEMES = ["light", "dark"];
/** The states the dev answers hold a question of the chat at (src/dev/answers/chatPlay.ts). */
export const PLAYED_STATES = ["asked", "loading", "thinking", "call", "step", "second", "writing", "checked", "replaced", "stopped", "failed"];
const PLAYED = PLAYED_STATES.map((play) => `view=chat&chat=1&ask=Lebensmittel%202026&play=${play}`);
export const VIEWS = [
  "view=documents",
  "view=documents&drop",
  "view=documents&focus=1",
  "view=documents&focus=3",
  "view=documents&focus=2",
  // A statement exported as CSV, its table in place of the page.
  "view=documents&focus=7",
  "view=documents&orders",
  "view=review",
  "view=accounts",
  "view=accounts&account=6",
  "view=accounts&bookings=1",
  "view=accounts&bookings=all",
  "view=accounts&recurring",
  "view=evaluations",
  "view=evaluations&page=gehalt",
  "view=evaluations&page=spartipps",
  "view=start",
  // Today crowded by a large import: the list at S folds the day, the line keeps its room.
  "view=start&busy",
  "view=taxes",
  "view=taxes&year=2024",
  // The rules by sender and period, and the dialog of a new one with what it takes.
  "view=taxes&rules",
  "view=taxes&rules=new",
  "view=chat",
  "view=chat&chat=1",
  // A question back with one choice, open.
  "view=chat&chat=3",
  // A question played through the way to its answer by the dev answers (src/dev/answers/chatPlay.ts), held at each
  // state: asked, the model loading, thinking, a call running, a step done, a step done while the next call runs, the
  // text growing, checked, replaced by code, stopped, failed.
  ...PLAYED,
  ...["ordner", "postfaecher", "namen", "kategorien", "partner", "modell", "archiv", "hintergrund", "darstellung", "ueber"].map((page) => `view=settings&page=${page}`),
];
export const LISTS = ["view=documents", "view=documents&orders", "view=review", "view=accounts", "view=accounts&bookings=all", "view=accounts&recurring"];
export const STATES = ["empty", "error", "slow"];
/** What the owner fits: the rail, a column folded, the sizes Klein and Groß, on the views with columns. */
export const FITS = ["rail", "fold", "size=klein", "size=gross"];
export const FITTED = ["view=documents", "view=accounts&bookings=all", "view=review", "view=evaluations", "view=chat"];
/** The words of rule 11 of knowledge/decision-views.md. */
export const WORDS = ["prüfen", "doppelt?", "fehlt", "bestätigt", "stimmt", "vollständig", "gelesen", "läuft", "beendet", "ohne Bank", "von Hand", "gestiegen", "bezahlt", "offen", "überfällig"];
