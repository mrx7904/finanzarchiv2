// The check of the views (#51, knowledge/decision-views.md): every view and sub page of the app, with the stand-in of
// the core (src/dev/mock.ts, invented data), in light and dark at 960 × 600, 1440 × 900 and the eight sizes of #84
// from a MacBook Air 13 to a wide 5K screen, and every list empty, failing and loading. It fails when something runs
// out of the window sideways, a control is covered, the content starts below a quarter of the height at 1440 × 900
// (rule 4), the top bar holds more than one primary button (rule 2), a state word is not one of rule 11, and since
// #84 when a view takes another step than the table of #84 gives, a row of a list or a table grows beyond its greatest
// width (`--row-most`, `--table-row-most` of tokens.css), a view built in steps leaves more than a third of its width
// empty at its reference size, a chart with an amount has no axis, or a chart shows a color outside the ramp, the
// three states and the lines of the panel, since #94 a read value is cut beside its mark and its buttons, since #95
// when the line of time of Start runs out of its panel, and since #104 when a mark of a chart in "Auswertungen" shows
// no tip with its amount on hover, or a tip that runs out of the window, covers its mark or stays. It drags the window from 1,280 to 5,120 px and back in steps of 40 px and
// fails when a view loses what was chosen or runs out sideways on the way. `--self-test` plants one fault per rule and
// fails unless each is found. It drives the Edge or Chrome of the system, or the Chrome for Testing that Playwright
// keeps in its cache, over the DevTools protocol, so no package is added.
//
//   npm run check:views
//   npm run check:views -- --self-test
//   npm run check:views -- --still        only the probes of #55 and #56
import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import path from "node:path";
import { createServer } from "vite";

/** The sizes of the window and the step of #84 each gives with the sidebar shown, at the size Mittel. */
const SIZES = [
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
const REFERENCES = ["1280×832", "2560×1440", "3840×2160", "5120×1440"];
/** The greatest width of a row, read from tokens.css so there is one number. */
const tokensCss = readFileSync(new URL("../src/ui/tokens.css", import.meta.url), "utf8");
const pixels = (name) => Number(new RegExp(`${name}:\\s*(\\d+)px`).exec(tokensCss)?.[1] ?? Number.NaN);
const ROW_MOST = { list: pixels("--row-most"), table: pixels("--table-row-most") };
/** The kinds of chart that draw an amount and so need an axis (src/ui/Charts.tsx). */
const AMOUNT_CHARTS = ["stacked", "paired", "line", "grid", "bridge", "days"];
/** The colors a chart may show: the ramp, the three states, and the panel with its lines, its hover and its choice. */
const CHART_COLORS = ["--cat-1", "--cat-2", "--cat-3", "--cat-4", "--cat-5", "--cat-6", "--ok", "--warn", "--danger", "--surface", "--line", "--line-strong", "--hover", "--selected"];
/** The blocks a view built in steps shows at the reference size of each step, as its issue's table says (#86 on). */
const BLOCKS = {
  // An invoice of one page that was paid (#88): a document of two pages and a waiting one are opened beside it.
  "view=documents&focus=1": {
    S: ["list", "page", "values"],
    M: ["list", "page", "values", "together", "sender"],
    L: ["strip", "list", "page", "values", "together", "sender", "text"],
    XL: ["list", "page", "values", "together", "sender", "text"],
  },
  // A chat of four questions, two of which made an "Aufstellung" (#90): what stands open beside the talk.
  "view=chat&chat=1": {
    S: [],
    M: ["breakdown"],
    L: ["breakdown", "sources"],
    XL: ["breakdown", "sources"],
  },
  // Four accounts, one differs, one misses a quarter, one is kept without statements (#91).
  "view=accounts": {
    S: ["accounts", "statements"],
    M: ["accounts", "lacking", "statements"],
    L: ["accounts", "lacking", "statements", "why", "moves"],
    XL: ["accounts", "lacking", "statements", "why", "moves"],
  },
  // A year of nine sections with the two lump sums and eleven documents (#92).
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
/** The months of a row of an account in Konten at each step (#91). */
const ACCOUNT_MONTHS = { "view=accounts": { S: 12, M: 24, L: 60, XL: 60 } };
/** The lanes of the line of time of Start (#89) at the reference size of each step. */
const LANES = { "view=start": { S: [], M: ["payments", "documents"], L: ["payments", "documents", "spending"], XL: ["payments", "documents", "spending"] } };
/**
 * The months side by side of "Umsätze" (#87) at the reference size of each step, and the greatest width of the rows of
 * a month that stands as a column. The one list of S holds its rows to `--row-most` as every list does (#101).
 */
const COLUMNS = { "view=accounts&bookings=all": { S: 1, M: 3, L: 4, XL: 6 } };
const MONTH_ROW_MOST = 760;
/** The drag of #84: these views, something chosen in each, from 1,280 to 5,120 px and back. */
const DRAG = { from: 1280, to: 5120, by: 40, height: 1440, views: [["view=documents", 2], ["view=accounts&bookings=all", 2], ["view=accounts&recurring", 1], ["view=review", 0], ["view=evaluations", -1]] };
const THEMES = ["light", "dark"];
const VIEWS = [
  "view=documents",
  "view=documents&drop",
  "view=documents&focus=1",
  "view=documents&focus=3",
  "view=documents&focus=2",
  // A statement exported as CSV, its table in place of the page (#102).
  "view=documents&focus=7",
  "view=documents&orders",
  "view=review",
  "view=accounts",
  "view=accounts&bookings=1",
  "view=accounts&bookings=all",
  "view=accounts&recurring",
  "view=evaluations",
  "view=evaluations&page=gehalt",
  "view=evaluations&page=spartipps",
  "view=start",
  // Today crowded by a large import (#95): the list at S folds the day, the line keeps its room.
  "view=start&busy",
  "view=taxes",
  "view=taxes&year=2024",
  "view=chat",
  "view=chat&chat=1",
  ...["ordner", "postfaecher", "namen", "kategorien", "partner", "modell", "archiv", "hintergrund", "darstellung", "ueber"].map((page) => `view=settings&page=${page}`),
];
const LISTS = ["view=documents", "view=documents&orders", "view=review", "view=accounts", "view=accounts&bookings=all", "view=accounts&recurring"];
const STATES = ["empty", "error", "slow"];
/** What the owner fits (#53): the rail, a column folded, the sizes Klein and Groß, on the views with columns. */
const FITS = ["rail", "fold", "size=klein", "size=gross"];
const FITTED = ["view=documents", "view=accounts&bookings=all", "view=review", "view=evaluations", "view=chat"];
/** The words of rule 11, "ohne Bank" that #48 added for an account without a balance of its bank, "gestiegen" of #52, the payment of an invoice of #63. */
const WORDS = ["prüfen", "doppelt?", "fehlt", "bestätigt", "stimmt", "vollständig", "gelesen", "läuft", "beendet", "ohne Bank", "gestiegen", "bezahlt", "offen", "überfällig"];

/** Runs in the page: every rule, each finding one sentence. `expected` is the step the size gives, `reference` whether it is the size of a draft. */
const rulesFor = ({ expected = null, reference = false, blocks = null, columns = null, lanes = null, months = null } = {}) => `(() => {
  const out = [];
  const W = innerWidth, H = innerHeight;
  const content = document.querySelector("[data-content]");
  if (${JSON.stringify(expected)} && content && content.dataset.step !== ${JSON.stringify(expected)}) out.push("the step is " + content.dataset.step + ", the table of #84 gives ${expected}");
  const widest = (selector) => Math.max(0, ...[...(content ? content.querySelectorAll(selector) : [])].filter((e) => !e.closest("[popover]")).map((e) => e.getBoundingClientRect().width));
  const listRow = widest("[role=option], li");
  if (listRow > ${ROW_MOST.list} + 1) out.push("a row of a list is " + Math.round(listRow) + " px wide, at most ${ROW_MOST.list}");
  const tableRow = widest("tr, [role=row]");
  if (tableRow > ${ROW_MOST.table} + 1) out.push("a row of a table is " + Math.round(tableRow) + " px wide, at most ${ROW_MOST.table}");
  const monthRow = widest("[data-month-column] [role=option]");
  if (monthRow > ${MONTH_ROW_MOST} + 1) out.push("a row of a month is " + Math.round(monthRow) + " px wide, at most ${MONTH_ROW_MOST}");
  if (${JSON.stringify(columns)} !== null && content) {
    const counted = Number(content.querySelector("[data-columns]")?.dataset.columns ?? 0);
    if (counted !== ${JSON.stringify(columns)}) out.push(counted + " months side by side, the table of #87 gives ${columns}");
  }
  // The line of time of Start (#89): its lanes, today at about a third, a calm S, and no two entries over each other.
  const line = content && content.querySelector("figure[data-chart=timeline]");
  if (line) {
    for (const lane of line.querySelectorAll("[data-lane]")) {
      const boxes = [...lane.querySelectorAll("[data-entry]")].map((e) => e.getBoundingClientRect()).filter((r) => r.width > 10);
      const over = boxes.some((a, i) => boxes.some((b, j) => j > i && a.left < b.right - 1 && b.left < a.right - 1 && a.top < b.bottom - 1 && b.top < a.bottom - 1));
      if (over) out.push("two entries of the lane " + lane.dataset.lane + " lie over each other");
    }
    const back = Number(line.dataset.daysBack), ahead = Number(line.dataset.daysAhead);
    const third = back / (back + ahead + 1);
    if (${reference} && (third < 0.03 || third > 0.45)) out.push("today stands at " + Math.round(third * 100) + " % of the line, about a third expected");
    if (${JSON.stringify(lanes)} !== null) {
      const shown = [...line.querySelectorAll("[data-lane]")].map((l) => l.dataset.lane).join(" ");
      if (shown !== ${JSON.stringify((lanes ?? []).join(" "))}) out.push("the lanes are [" + shown + "], the table of #89 gives [" + ${JSON.stringify((lanes ?? []).join(" "))} + "]");
      if (${JSON.stringify(expected)} === "S") {
        const lines = line.querySelectorAll("[data-axis] > div").length, marks = line.querySelectorAll("[data-mark]").length;
        if (lines !== 3 || marks > 2) out.push("S is not calm: " + lines + " lines and " + marks + " marks, 3 and at most 2 drawn");
      }
    }
  }
  // Start (#95): the line keeps its panel, nothing of it is drawn below the panel's lower edge over what follows.
  for (const panel of content ? content.querySelectorAll("[data-block=line]") : []) {
    const bottom = panel.getBoundingClientRect().bottom;
    const lowest = Math.max(bottom, ...[...panel.querySelectorAll("*")].map((e) => e.getBoundingClientRect()).filter((r) => r.width > 0 && r.height > 0).map((r) => r.bottom));
    if (lowest > bottom + 1) { out.push("the line runs out of its panel by " + Math.round(lowest - bottom) + " px"); break; }
  }
  // Konten (#91): no gap at the bottom, the months of each step, one line per account at S.
  const steppedBox = content && content.querySelector("[data-steps]");
  if (${reference} && steppedBox) {
    const box = steppedBox.getBoundingClientRect();
    const bottom = box.bottom - parseFloat(getComputedStyle(steppedBox).paddingBottom || "0");
    for (const column of steppedBox.querySelectorAll("[data-column]")) {
      const gap = Math.round(bottom - column.getBoundingClientRect().bottom);
      if (gap > 24) out.push("a column ends " + gap + " px above the lower edge, at most 24");
    }
  }
  if (${JSON.stringify(months)} !== null && content) {
    for (const row of content.querySelectorAll("[data-account]")) {
      const shown = row.querySelectorAll("[role=group] button").length;
      if (shown !== ${JSON.stringify(months)}) { out.push("an account shows " + shown + " months, the table of #91 gives ${months}"); break; }
    }
  }
  if (${JSON.stringify(expected)} === "S" && content) {
    for (const row of content.querySelectorAll("[data-account]")) {
      if (row.getBoundingClientRect().height > 56) { out.push("an account takes a second line at S: " + Math.round(row.getBoundingClientRect().height) + " px"); break; }
    }
  }
  // Steuern (#92): the notice stands in every step in sight without scrolling.
  if (content && content.querySelector("[data-taxes]")) {
    const notice = content.querySelector("[data-notice]");
    const box = notice && notice.getBoundingClientRect();
    if (!notice || !notice.textContent.includes("Keine Steuerberatung")) out.push("Steuern shows no notice that it is no tax advice");
    else if (box.top < 0 || box.bottom > H || box.height === 0) out.push("the notice of Steuern is out of sight");
  }
  const stepped = content && content.querySelector("[data-steps]");
  if (${reference} && stepped && stepped.scrollHeight > stepped.clientHeight + 1) out.push("the view scrolls at its reference size by " + (stepped.scrollHeight - stepped.clientHeight) + " px");
  if (${JSON.stringify(blocks)} && content) {
    const shown = [...content.querySelectorAll("[data-block]")].map((b) => b.dataset.block).sort().join(" ");
    const wanted = [...${JSON.stringify(blocks ?? [])}].sort().join(" ");
    if (shown !== wanted) out.push("the blocks are [" + shown + "], the table gives [" + wanted + "]");
  }
  if (${reference} && content && content.querySelector("[data-steps]")) {
    const box = content.getBoundingClientRect();
    const right = Math.max(box.left, ...[...content.querySelectorAll("*")].map((e) => e.getBoundingClientRect()).filter((r) => r.width > 0 && r.height > 0).map((r) => r.right));
    if (right - box.left < (box.width * 2) / 3) out.push("the view leaves " + Math.round(box.right - right) + " px of " + Math.round(box.width) + " empty at the right");
  }
  if (content) {
    const amounts = ${JSON.stringify(AMOUNT_CHARTS)};
    for (const chart of content.querySelectorAll("figure[data-chart]")) if (amounts.includes(chart.dataset.chart) && !chart.querySelector("[data-axis]")) out.push("a chart " + chart.dataset.chart + " with an amount and no axis");
    const charts = content.querySelectorAll("[data-chart]");
    if (charts.length > 0) {
      const probe = document.createElement("span");
      charts[0].append(probe);
      const allowed = new Set(${JSON.stringify(CHART_COLORS)}.map((token) => { probe.style.backgroundColor = "var(" + token + ")"; return getComputedStyle(probe).backgroundColor; }));
      probe.remove();
      const empty = (c) => !c || c === "none" || c === "transparent" || /rgba\\(.*,\\s*0\\)$/.test(c);
      const shapes = ["path", "rect", "circle", "line", "polyline", "polygon", "ellipse"];
      let wrong = null;
      for (const chart of charts) {
        for (const el of [chart, ...chart.querySelectorAll("*")]) {
          const s = getComputedStyle(el);
          const colors = [s.backgroundColor, ...(shapes.includes(el.tagName.toLowerCase()) ? [s.fill, s.stroke] : [])];
          wrong = colors.find((c) => !empty(c) && !allowed.has(c)) ?? null;
          if (wrong) { out.push("a chart " + chart.dataset.chart + " shows " + wrong + ", outside the ramp and the three states"); break; }
        }
        if (wrong) break;
      }
    }
  }
  if (document.documentElement.scrollWidth > W + 1) out.push("runs out sideways: the page is " + document.documentElement.scrollWidth + " px wide");
  for (const el of content ? content.querySelectorAll("*") : []) {
    const r = el.getBoundingClientRect();
    if (r.width > 0 && r.height > 0 && r.right > W + 1) { out.push("runs out sideways: " + el.tagName.toLowerCase() + " ends at " + Math.round(r.right) + " px"); break; }
  }
  const clipped = (el, x, y) => {
    for (let p = el.parentElement; p; p = p.parentElement) {
      const s = getComputedStyle(p);
      if (/(auto|scroll|hidden)/.test(s.overflow + s.overflowX + s.overflowY)) {
        const q = p.getBoundingClientRect();
        if (y < q.top || y > q.bottom || x < q.left || x > q.right) return true;
      }
    }
    return false;
  };
  const underSticky = (hit) => { for (let p = hit; p; p = p.parentElement) if (getComputedStyle(p).position === "sticky") return true; return false; };
  // An open modal dialog makes the view behind it inert, so only what stands in the dialog can be covered.
  const modal = document.querySelector("dialog:modal");
  for (const el of (modal ?? document).querySelectorAll("button, [role=option], input, select, a[href]")) {
    const r = el.getBoundingClientRect();
    if (r.width < 4 || r.height < 4) continue;
    const x = r.left + r.width / 2, y = r.top + r.height / 2;
    if (x < 0 || y < 0 || x >= W || y >= H || clipped(el, x, y)) continue;
    const hit = document.elementFromPoint(x, y);
    // An opened list lies over the view on purpose, as a menu does (#74).
    if (hit && hit.closest("[popover]:popover-open") && !el.closest("[popover]")) continue;
    if (hit && !el.contains(hit) && !hit.contains(el) && !underSticky(hit)) out.push("covered: " + (el.getAttribute("aria-label") || el.textContent || el.tagName).trim().slice(0, 40));
  }
  // An empty state is the one thing that stands in the middle (rule 4).
  if (W === 1440 && H === 900 && content && !content.querySelector("[data-empty]")) {
    const first = [...content.querySelectorAll("section, nav, form, .rounded-panel, [role=listbox], p, h2, [role=status]")].find((e) => e.getBoundingClientRect().height > 0);
    if (first && first.getBoundingClientRect().top > H / 4) out.push("the content starts at " + Math.round(first.getBoundingClientRect().top) + " px");
  }
  // A read value is never cut or squeezed away beside its mark and its buttons (#94).
  for (const value of document.querySelectorAll("[data-read-value]")) {
    const r = value.getBoundingClientRect();
    if (r.height === 0 && r.width === 0) continue;
    if (r.width < 48 || value.scrollWidth > value.clientWidth + 1) out.push("a value cut to " + Math.round(r.width) + " px: " + value.textContent.trim().slice(0, 30));
  }
  const header = document.querySelector("header");
  const primaries = header ? header.querySelectorAll("button[data-kind=primary]").length : 0;
  if (primaries > 1) out.push(primaries + " primary buttons in the top bar");
  // Every list to choose from is drawn by the design system, none by the system (#74).
  if (document.querySelector("select")) out.push("a native select, drawn by the system");
  const words = ${JSON.stringify(WORDS)};
  for (const capsule of document.querySelectorAll("[data-state]")) {
    const word = capsule.textContent.trim();
    if (!words.includes(word)) out.push("a state word outside rule 11: " + word);
  }
  return out;
})()`;
const RULES = rulesFor();

/** One fault per rule, planted into the page of Dokumente for the self-test. */
const PLANTS = {
  sideways: `document.querySelector("[data-content]").append(Object.assign(document.createElement("div"), { style: "width:4000px;height:10px" }))`,
  covered: `(() => { const b = [...document.querySelectorAll("[data-content] button, [data-content] [role=option]")].find((e) => e.getBoundingClientRect().width > 8); const r = b.getBoundingClientRect(); document.body.append(Object.assign(document.createElement("div"), { style: "position:fixed;z-index:50;left:" + r.left + "px;top:" + r.top + "px;width:" + r.width + "px;height:" + r.height + "px;background:red" })); })()`,
  late: `document.querySelector("[data-content]").prepend(Object.assign(document.createElement("div"), { style: "height:400px;flex:none" }))`,
  primary: `(() => { const h = document.querySelector("header"); for (let i = 0; i < 2; i += 1) { const b = document.createElement("button"); b.dataset.kind = "primary"; b.textContent = "Mehr"; h.append(b); } })()`,
  select: `document.querySelector("[data-content]").append(document.createElement("select"))`,
  word: `(() => { const s = document.createElement("span"); s.dataset.state = ""; s.textContent = "erledigt"; document.querySelector("[data-content]").append(s); })()`,
  step: `document.querySelector("[data-content]").dataset.step = "XL"`,
  row: `(() => { const l = document.createElement("div"); l.setAttribute("role", "listbox"); const o = document.createElement("div"); o.setAttribute("role", "option"); o.style.width = "${ROW_MOST.list + 200}px"; l.append(o); document.querySelector("[data-content]").append(l); })()`,
  table: `(() => { const t = document.createElement("div"); t.setAttribute("role", "row"); t.style.width = "${ROW_MOST.table + 200}px"; document.querySelector("[data-content]").append(t); })()`,
  empty: `(() => { const c = document.querySelector("[data-content]"); c.firstElementChild?.setAttribute("data-steps", ""); c.style.paddingRight = "70%"; })()`,
  axis: `(() => { const f = document.createElement("figure"); f.dataset.chart = "stacked"; document.querySelector("[data-content]").append(f); })()`,
  scrolls: `(() => { const c = document.querySelector("[data-content]"); const v = document.createElement("div"); v.dataset.steps = ""; v.style.cssText = "height:300px;overflow:auto;flex:none"; v.append(Object.assign(document.createElement("div"), { style: "height:900px;width:2400px" })); c.prepend(v); })()`,
  blocks: `(() => { const b = document.createElement("section"); b.dataset.block = "extra"; document.querySelector("[data-content]").append(b); })()`,
  month: `(() => { const m = document.createElement("div"); m.dataset.month = "2026-03"; m.dataset.monthColumn = ""; const o = document.createElement("div"); o.setAttribute("role", "option"); o.style.width = "${MONTH_ROW_MOST + 100}px"; m.append(o); document.querySelector("[data-content]").append(m); })()`,
  columns: `(() => { const c = document.createElement("div"); c.dataset.columns = "2"; document.querySelector("[data-content]").append(c); })()`,
  overlap: `(() => { const f = document.createElement("figure"); f.dataset.chart = "timeline"; f.dataset.daysBack = "7"; f.dataset.daysAhead = "16"; f.innerHTML = '<div data-lane="payments" style="position:relative;height:40px"><button data-entry style="position:absolute;left:0;width:80px;height:20px"></button><button data-entry style="position:absolute;left:40px;width:80px;height:20px"></button></div><div data-axis></div>'; document.querySelector("[data-content]").append(f); })()`,
  gap: `(() => { const c = document.querySelector("[data-content]"); const v = document.createElement("div"); v.dataset.steps = ""; v.style.cssText = "height:600px;flex:none;padding-bottom:24px"; const col = document.createElement("div"); col.dataset.column = ""; col.style.height = "200px"; v.append(col); c.prepend(v); })()`,
  line: `(() => { const r = document.createElement("div"); r.dataset.account = ""; r.style.height = "90px"; document.querySelector("[data-content]").append(r); })()`,
  notice: `(() => { const t = document.createElement("div"); t.dataset.taxes = ""; document.querySelector("[data-content]").append(t); })()`,
  value: `(() => { const v = document.createElement("span"); v.dataset.readValue = ""; v.style.cssText = "display:block;width:12px;overflow:hidden;white-space:nowrap"; v.textContent = "Beispiel Musikhaus"; document.querySelector("[data-content]").append(v); })()`,
  panel: `(() => { const s = document.createElement("section"); s.dataset.block = "line"; s.style.cssText = "height:40px;flex:none"; const f = document.createElement("div"); f.style.height = "200px"; s.append(f); document.querySelector("[data-content]").append(s); })()`,
  color: `(() => { const f = document.createElement("figure"); f.dataset.chart = "course"; f.innerHTML = '<span style="display:block;width:20px;height:20px;background:#2a78d6"></span>'; document.querySelector("[data-content]").append(f); })()`,
};
/** The size a plant is tried at: the size of the rule it breaks. */
const PLANT_SIZE = { step: [2560, 1440, "S"], empty: [2560, 1440, "M"], scrolls: [2560, 1440, "M"], gap: [2560, 1440, "M"], line: [1280, 832, "S"] };
/** The blocks a plant is held against. */
const PLANT_BLOCKS = { blocks: [] };
/** The months a plant is held against. */
const PLANT_COLUMNS = { columns: 3 };

/**
 * The probe of #55: a question of "Prüfen" at 1600 × 900 with the scroll bars shown, counted over 3 seconds. A page
 * that flickers asks the core again and again, a page that stands asks once per page and size.
 */
const STILL = { size: [1600, 900], seconds: 3, most: 2 };
/** The fault the self-test plants for the probe: a page that asks every 50 ms. */
/** The probe of #56: a document of 32 pages at 100 %, the pages asked after opening and while scrolling to the last. */
const SCROLLING = { pages: 32, most: 4 };
/** The fault the self-test plants for it: a page asked twice at one width. */
const TWICE = "window.__asked.push(window.__asked.find((key) => key.startsWith(\"6:\")))";
/** The probe of #60: Dokumente with 5,000 invented rows opens within `openMs` and scrolls without a frame over `frameMs`. */
const FLUID = { rows: 5000, openMs: 300, frameMs: 50 };
const FLICKER = `setInterval(() => window.__TAURI_INTERNALS__.invoke("page_image", { document: 2, page: 1, width: 640 }), 50)`;
/**
 * The probe of #96: the category of a booking opened with its 28 invented categories, scrolled to the middle, the
 * pointer moved onto a row there. The list stays where it was scrolled, by at most `moves` px after `waitMs`, and End
 * still scrolls the last row into the list.
 */
const LONG = { least: 20, waitMs: 200, moves: 2 };
/** The fault the self-test plants for it: the list scrolled back to its top when the pointer moves on a row, as before #96. */
const JUMP = `document.querySelector("[role=listbox]:popover-open").addEventListener("mousemove", (event) => { event.currentTarget.scrollTop = 0; })`;
/**
 * The probe of #104: in "Auswertungen" at the reference sizes of S, M and L and in "Umsätze" at M, the pointer on the
 * first and the last mark of every chart with an amount. Each shows within `waitMs` one tip with an amount in euros,
 * inside the window, beside its mark and never on it, and the tip goes when the pointer leaves the chart.
 */
const TIPS = { waitMs: 400, places: [["view=evaluations", [1280, 832], "light"], ["view=evaluations", [2560, 1440], "dark"], ["view=evaluations", [3840, 2160], "light"], ["view=accounts&bookings=all", [2560, 1440], "dark"]] };
/** The faults the self-test plants for it: a tip pushed out of the window, and no tip at all. */
const TIP_OUT = `document.head.append(Object.assign(document.createElement("style"), { textContent: "[data-chart-tip] { left: -400px !important; }" }))`;
const TIP_GONE = `document.head.append(Object.assign(document.createElement("style"), { textContent: "[data-chart-tip] { display: none !important; }" }))`;

/** The Chrome for Testing that Playwright keeps in its cache, newest first, on a machine without Chrome or Edge. */
function playwrightChromes() {
  const caches = [path.join(homedir(), "Library/Caches/ms-playwright"), path.join(homedir(), ".cache/ms-playwright"), path.join(homedir(), "AppData/Local/ms-playwright")];
  return caches.flatMap((cache) => {
    if (!existsSync(cache)) return [];
    return readdirSync(cache)
      .filter((name) => /^chromium-\d+$/.test(name))
      .sort((a, b) => Number(b.split("-")[1]) - Number(a.split("-")[1]))
      .flatMap((name) => [
        path.join(cache, name, "chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing"),
        path.join(cache, name, "chrome-mac/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing"),
        path.join(cache, name, "chrome-linux/chrome"),
        path.join(cache, name, "chrome-win/chrome.exe"),
      ]);
  });
}

function browserPath() {
  const candidates = [
    process.env.CHECK_VIEWS_BROWSER,
    "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
    "C:/Program Files/Microsoft/Edge/Application/msedge.exe",
    "C:/Program Files/Google/Chrome/Application/chrome.exe",
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
    ...playwrightChromes(),
    "/usr/bin/google-chrome",
    "/usr/bin/chromium",
  ].filter(Boolean);
  return candidates.find((candidate) => existsSync(candidate));
}

/** A small client of the DevTools protocol over the WebSocket of Node. */
async function connect(url) {
  const socket = new WebSocket(url);
  await new Promise((resolve, reject) => {
    socket.addEventListener("open", resolve, { once: true });
    socket.addEventListener("error", reject, { once: true });
  });
  let next = 0;
  const waiting = new Map();
  const listeners = new Set();
  socket.addEventListener("message", (event) => {
    const message = JSON.parse(String(event.data));
    if (message.id && waiting.has(message.id)) {
      const { resolve, reject } = waiting.get(message.id);
      waiting.delete(message.id);
      if (message.error) reject(new Error(message.error.message));
      else resolve(message.result);
    } else for (const listener of listeners) listener(message);
  });
  return {
    send(method, params = {}) {
      next += 1;
      const id = next;
      socket.send(JSON.stringify({ id, method, params }));
      return new Promise((resolve, reject) => waiting.set(id, { resolve, reject }));
    },
    once(method) {
      return new Promise((resolve) => {
        const listener = (message) => {
          if (message.method === method) {
            listeners.delete(listener);
            resolve(message.params);
          }
        };
        listeners.add(listener);
      });
    },
    close: () => socket.close(),
  };
}

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function main() {
  const selfTest = process.argv.includes("--self-test");
  const executable = browserPath();
  if (!executable) {
    console.error("Kein Edge oder Chrome gefunden, CHECK_VIEWS_BROWSER setzen.");
    process.exit(1);
  }
  const server = await createServer({ server: { port: 1431, strictPort: true }, logLevel: "error" });
  await server.listen();
  const profile = mkdtempSync(path.join(tmpdir(), "check-views-"));
  const browser = spawn(executable, ["--headless=new", "--remote-debugging-port=9333", `--user-data-dir=${profile}`, "--no-first-run", "about:blank"], { stdio: "ignore" });
  let page;
  const started = Date.now();
  const findings = [];
  try {
    let target = null;
    for (let tries = 0; tries < 50 && !target; tries += 1) {
      await sleep(200);
      try {
        const listed = await (await fetch("http://127.0.0.1:9333/json/list")).json();
        target = listed.find((entry) => entry.type === "page");
      } catch {
        // The browser is not listening yet.
      }
    }
    if (!target) throw new Error("Der Browser antwortet nicht.");
    page = await connect(target.webSocketDebuggerUrl);
    await page.send("Page.enable");
    const open = async (query, [width, height], theme, settle = 900) => {
      await page.send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false });
      await page.send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-color-scheme", value: theme }] });
      const loaded = page.once("Page.loadEventFired");
      await page.send("Page.navigate", { url: `http://localhost:1431/?${query}` });
      await loaded;
      await sleep(settle);
      // Under load a view may still measure itself: wait until the size of the content stands for two frames (#114).
      await page.send("Runtime.evaluate", {
        expression: `new Promise((done) => { let last = ""; let still = 0; const look = (tries) => { const c = document.querySelector("[data-content]"); const now = c ? [...c.querySelectorAll("[data-block], figure")].map((e) => Math.round(e.getBoundingClientRect().height)).join(",") : ""; still = now === last ? still + 1 : 0; last = now; if (still >= 2 || tries > 60) done(); else requestAnimationFrame(() => look(tries + 1)); }; requestAnimationFrame(() => look(0)); })`,
        awaitPromise: true,
      });
    };
    const evaluate = async (expression) => (await page.send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true })).result.value;
    const click = (text) => `[...document.querySelectorAll("button, [role=option]")].find((b) => b.textContent.trim() === ${JSON.stringify(text)} || b.getAttribute("aria-label") === ${JSON.stringify(text)})?.click()`;
    /** Prüfen at its 100 %, and Dokumente at 150 %: the first document opened, then five times "Größer". */
    const still = async (plant) => {
      const found = [];
      for (const [view, steps] of [
        ["view=review", [click("Der Reihe nach prüfen")]],
        ["view=documents", [`document.querySelector("[data-content] [role=listbox][aria-label=Dokumente] [role=option]")?.click()`, ...Array(5).fill(click("Größer"))]],
      ]) {
        await open(`mock&${view}`, STILL.size, "light");
        await evaluate("window.__calls.page_image = 0");
        for (const step of steps) {
          await evaluate(step);
          await sleep(50);
        }
        if (plant) await evaluate(plant);
        await sleep(STILL.seconds * 1000);
        const calls = await evaluate("window.__calls.page_image ?? 0");
        // Dokumente asks for the thumbnails of its list too, one per document.
        const most = STILL.most + (view === "view=documents" ? await evaluate("document.querySelectorAll(\"[data-content] [role=listbox][aria-label=Dokumente] [role=option]\").length") : 0);
        console.log(`still: ${view} ${calls} call(s) of page_image in ${STILL.seconds} s, at most ${most}`);
        if (calls > most) found.push(`${view} ${STILL.size.join("×")}: ${calls} calls of page_image in ${STILL.seconds} s, at most ${most}`);
      }
      // A page that cannot be rendered says so in its box.
      await open("mock=nopage&view=documents", STILL.size, "light");
      await evaluate(`document.querySelector("[data-content] [role=listbox][aria-label=Dokumente] [role=option]")?.click()`);
      await sleep(400);
      if (!(await evaluate(`[...document.querySelectorAll("[data-content] span")].some((e) => e.textContent === "Keine Vorschau" && e.getBoundingClientRect().width > 40)`))) found.push("view=documents nopage: no \"Keine Vorschau\" for a page that cannot be rendered");
      return found;
    };
    const scrolling = async (plant) => {
      await open("mock&view=documents", STILL.size, "light");
      await evaluate(`[...document.querySelectorAll("[role=option]")].find((e) => e.textContent.includes("Jahresauszug"))?.click()`);
      await sleep(400);
      await evaluate("window.__asked.length = 0");
      for (let step = 0; step < 3; step += 1) {
        await evaluate(click("Größer"));
        await sleep(300);
      }
      await sleep(600);
      const opened = await evaluate("window.__asked.filter((key) => key.startsWith(\"6:\")).length");
      const last = await evaluate(`(async () => { const view = document.querySelector("[data-pages]"); for (let top = 0; top <= view.scrollHeight; top += 300) { view.scrollTop = top; await new Promise((r) => setTimeout(r, 40)); } await new Promise((r) => setTimeout(r, 400)); return [...document.querySelectorAll("span")].find((e) => e.textContent.trim().endsWith(" von ${SCROLLING.pages}"))?.textContent.trim(); })()`);
      if (plant) await evaluate(plant);
      const twice = await evaluate("window.__asked.filter((key, at, all) => key.startsWith(\"6:\") && all.indexOf(key) !== at).length");
      console.log(`scrolling: ${opened} page(s) asked after opening at 100 %, at most ${SCROLLING.most}, ${twice} asked twice, the count at the end "${last}"`);
      const found = [];
      if (opened > SCROLLING.most) found.push(`documents 32 pages: ${opened} pages asked after opening, at most ${SCROLLING.most}`);
      if (twice > 0) found.push(`documents 32 pages: ${twice} pages asked twice at one width while scrolling`);
      if (last !== `${SCROLLING.pages} von ${SCROLLING.pages}`) found.push(`documents 32 pages: the count reads "${last}" at the last page`);
      return found;
    };
    const fluid = async () => {
      await open(`mock&rows=${FLUID.rows}&view=start`, [1440, 900], "light", 1500);
      const opened = await evaluate(`(async () => {
        const go = [...document.querySelectorAll("button, a")].find((e) => e.textContent.trim() === "Dokumente");
        const started = performance.now();
        go?.click();
        while (!document.querySelector("[data-content] [role=listbox][aria-label=Dokumente] [role=option]") && performance.now() - started < 10000) await new Promise((r) => requestAnimationFrame(r));
        await new Promise((r) => requestAnimationFrame(r));
        return Math.round(performance.now() - started);
      })()`);
      const frame = await evaluate(`(async () => {
        const list = document.querySelector("[data-content] [role=listbox][aria-label=Dokumente] [role=option]")?.closest(".overflow-y-auto");
        if (!list) return -1;
        let last = performance.now(), worst = 0;
        for (let step = 0; step < 90; step += 1) {
          list.scrollTop += 600;
          await new Promise((r) => requestAnimationFrame(r));
          const now = performance.now();
          worst = Math.max(worst, now - last);
          last = now;
        }
        list.scrollTop = list.scrollHeight;
        await new Promise((r) => setTimeout(r, 200));
        const end = [...list.querySelectorAll("[role=option]")].at(-1)?.textContent ?? "";
        return end.includes("5000") ? Math.round(worst) : -1;
      })()`);
      // End leads to the last of all rows, not to the last row drawn.
      const end = await evaluate(`(async () => {
        const first = document.querySelector("[data-content] [role=listbox][aria-label=Dokumente] [role=option]");
        first?.click();
        first?.focus();
        await new Promise((r) => setTimeout(r, 100));
        document.activeElement?.dispatchEvent(new KeyboardEvent("keydown", { key: "End", bubbles: true }));
        await new Promise((r) => setTimeout(r, 400));
        return document.querySelector("[data-content] [role=listbox][aria-label=Dokumente] [aria-selected=true]")?.textContent ?? "";
      })()`);
      if (!String(end).includes("5000")) findings.push(`documents ${FLUID.rows} rows: End chose "${String(end).slice(0, 40)}", not the last row`);
      console.log(`fluid: Dokumente with ${FLUID.rows} rows opened in ${opened} ms, at most ${FLUID.openMs}, the longest frame while scrolling ${frame} ms, at most ${FLUID.frameMs}`);
      const found = [];
      if (opened > FLUID.openMs) found.push(`documents ${FLUID.rows} rows: opened in ${opened} ms, at most ${FLUID.openMs}`);
      if (typeof frame !== "number" || frame < 0 || frame > FLUID.frameMs) found.push(`documents ${FLUID.rows} rows: a frame of ${frame} ms while scrolling, at most ${FLUID.frameMs}`);
      return found;
    };
    /** The probe of #88: at XL a statement of three pages shows two side by side, each asked once, beside one call per small image of the list. */
    const twoPages = async () => {
      await open("mock&view=documents&focus=3", [5120, 1440], "light", 600);
      // The calls are counted from the load of the page on, the reload of `open` gives a fresh count.
      await sleep(2500);
      const calls = await evaluate("window.__calls.page_image ?? 0");
      const thumbs = await evaluate(`document.querySelectorAll("[data-content] [role=listbox][aria-label=Dokumente] [role=option]").length`);
      const pages = await evaluate(`document.querySelectorAll('[data-block="page"] img').length`);
      console.log(`two pages: ${pages} pages shown, ${calls} call(s) of page_image after opening, at most ${2 + thumbs}`);
      const found = [];
      if (pages !== 2) found.push(`documents XL: ${pages} pages side by side, 2 expected`);
      if (calls > 2 + thumbs) found.push(`documents XL: ${calls} calls of page_image, at most ${2 + thumbs}`);
      return found;
    };
    /** The probe of #87: a month of 400 bookings scrolls in its column without a frame over 50 ms. */
    const busyMonth = async () => {
      await open("mock&busy&view=accounts&bookings=all", [2560, 1440], "light", 1500);
      const frame = await evaluate(`(async () => {
        const column = document.querySelector('[data-month="2026-03"] .overflow-y-auto');
        if (!column) return -1;
        let last = performance.now(), worst = 0;
        for (let step = 0; step < 60; step += 1) {
          column.scrollTop += 400;
          await new Promise((r) => requestAnimationFrame(r));
          const now = performance.now();
          worst = Math.max(worst, now - last);
          last = now;
        }
        return Math.round(worst);
      })()`);
      console.log(`busy month: the longest frame while scrolling a month of 400 bookings ${frame} ms, at most ${FLUID.frameMs}`);
      return frame < 0 || frame > FLUID.frameMs ? [`bookings: a month of 400 bookings scrolls with a frame of ${frame} ms, at most ${FLUID.frameMs}`] : [];
    };
    /** The probe of #64: "Umsätze" loads its next months as the list scrolls to its end, until all 306 bookings show (#87: as months at S). */
    const endless = async () => {
      await open("mock&view=accounts&bookings=all", [1440, 900], "light", 1500);
      const shown = await evaluate(`(async () => {
        const section = document.querySelector('section[aria-label="Umsätze"]');
        const list = section?.querySelector("[data-month]")?.parentElement;
        for (let step = 0; step < 40 && list; step += 1) {
          list.scrollTop = list.scrollHeight;
          await new Promise((r) => setTimeout(r, 120));
        }
        return section?.querySelectorAll("[data-booking]").length ?? 0;
      })()`);
      console.log(`endless: ${shown} bookings shown after scrolling to the end`);
      return shown === 306 ? [] : [`bookings: scrolled to the end, ${shown} of 306 bookings show`];
    };
    const long = async (plant) => {
      await open("mock&view=accounts&bookings=all", [1440, 900], "light", 1500);
      // The first booking of the months side by side (#87), never a row of an opened list.
      await evaluate(`[...document.querySelectorAll("[data-content] [role=listbox][aria-label] [role=option]")].find((e) => !e.closest("[popover]"))?.click()`);
      await sleep(400);
      // The field "Kategorie" of the booking's detail: the last one so named, after the filter of the list (#107).
      await evaluate(`[...document.querySelectorAll("[role=combobox]")].filter((c) => document.getElementById(c.getAttribute("aria-labelledby") ?? "")?.textContent?.trim().startsWith("Kategorie")).at(-1)?.click()`);
      await sleep(300);
      if (plant) await evaluate(plant);
      const seen = await evaluate(`(async () => {
        const list = document.querySelector("[role=listbox]:popover-open");
        if (!list) return { options: 0 };
        const options = list.querySelectorAll("[role=option]").length;
        const middle = Math.round((list.scrollHeight - list.clientHeight) / 2);
        list.scrollTop = middle;
        await new Promise((r) => requestAnimationFrame(r));
        const before = list.scrollTop;
        const box = list.getBoundingClientRect();
        const row = document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2)?.closest("[role=option]");
        row?.dispatchEvent(new MouseEvent("mousemove", { bubbles: true, clientX: box.left + box.width / 2, clientY: box.top + box.height / 2 }));
        await new Promise((r) => setTimeout(r, ${LONG.waitMs}));
        const after = list.scrollTop;
        const tinted = row?.classList.contains("bg-selected") ?? false;
        const field = document.querySelector('[role=combobox][aria-expanded="true"]');
        field?.dispatchEvent(new KeyboardEvent("keydown", { key: "End", bubbles: true }));
        await new Promise((r) => setTimeout(r, 200));
        const last = [...list.querySelectorAll("[role=option]")].at(-1)?.getBoundingClientRect();
        const ended = Boolean(last) && last.top >= list.getBoundingClientRect().top - 1 && last.bottom <= list.getBoundingClientRect().bottom + 1;
        return { options, scrolls: list.scrollHeight > list.clientHeight, before, after, tinted, ended };
      })()`);
      console.log(`long: ${seen.options} options, scrolled to ${seen.before} px, after the pointer on a row ${seen.after} px, at most ${LONG.moves} px apart, the row tinted ${seen.tinted}, End shows the last ${seen.ended}`);
      const found = [];
      if (seen.options < LONG.least || !seen.scrolls) found.push(`category of a booking: ${seen.options} options that do not scroll, at least ${LONG.least} wanted`);
      else if (Math.abs(seen.after - seen.before) > LONG.moves) found.push(`category of a booking: the list scrolled to ${seen.before} px jumped to ${seen.after} px when the pointer moved on a row`);
      if (seen.options >= LONG.least && !seen.tinted) found.push("category of a booking: the row under the pointer is not tinted");
      if (seen.options >= LONG.least && !seen.ended) found.push("category of a booking: End did not scroll the last row into the list");
      return found;
    };
    const tips = async (plant) => {
      const found = [];
      let hovered = 0;
      for (const [view, size, theme] of plant ? TIPS.places.slice(0, 1) : TIPS.places) {
        await open(`mock&${view}`, size, theme, 1200);
        if (plant) await evaluate(plant);
        // The marks to hover, as points of the window: the first and the last of each chart with an amount.
        const marks = await evaluate(`(() => {
          const H = document.documentElement.clientHeight;
          const out = [];
          for (const figure of document.querySelectorAll("[data-content] figure[data-chart]")) {
            if (!${JSON.stringify(AMOUNT_CHARTS)}.includes(figure.dataset.chart)) continue;
            const parts = figure.querySelectorAll("[data-tip^='s:']");
            const all = [...(parts.length > 0 ? parts : figure.querySelectorAll("[data-tip], [data-tip-area]"))].filter((m) => {
              const r = m.getBoundingClientRect();
              if (r.width < 2 || r.height < 2 || r.top < 0 || r.bottom > H) return false;
              const hit = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
              return Boolean(hit) && (hit === m || m.contains(hit)) && hit.closest("[data-tip], [data-tip-area]") === m;
            });
            for (const m of new Set([all[0], all.at(-1)])) {
              if (!m) continue;
              const r = m.getBoundingClientRect();
              out.push({ chart: figure.dataset.chart, x: Math.round(r.left + r.width / 2), y: Math.round(r.top + r.height / 2) });
            }
          }
          return out;
        })()`);
        for (const mark of marks) {
          hovered += 1;
          await page.send("Input.dispatchMouseEvent", { type: "mouseMoved", x: mark.x, y: mark.y });
          await sleep(TIPS.waitMs);
          const seen = await evaluate(`(() => {
            const W = document.documentElement.clientWidth, H = document.documentElement.clientHeight;
            const tips = [...document.querySelectorAll("[data-chart-tip]")];
            const tip = tips[0];
            const r = tip && tip.getBoundingClientRect();
            if (!tip || r.width === 0 || r.height === 0) return { shown: tips.length, text: "" };
            const hit = document.elementFromPoint(${mark.x}, ${mark.y});
            const area = hit && hit.closest("[data-tip-area]");
            const mark = area ? area.querySelector("span") : hit && hit.closest("[data-tip]");
            const anchor = mark && (mark.closest("[data-tip-column]") ?? mark).getBoundingClientRect();
            const markBox = mark && mark.getBoundingClientRect();
            const covers = Boolean(anchor) && r.left < anchor.right - 1 && anchor.left < r.right - 1 && r.top < markBox.bottom - 1 && markBox.top < r.bottom - 1;
            return { shown: tips.length, text: tip.textContent, inside: r.left >= 0 && r.top >= 0 && r.right <= W && r.bottom <= H, covers, box: [r.left, r.top, r.right, r.bottom].map(Math.round).join(",") };
          })()`);
          const where = `${view} ${size.join("×")} ${theme}, ${mark.chart} at ${mark.x},${mark.y}`;
          if (seen.shown === 0 || !seen.text) found.push(`${where}: no tip on hover`);
          else if (!/\d,\d\d €/.test(seen.text)) found.push(`${where}: the tip "${seen.text.slice(0, 60)}" has no amount`);
          else if (!seen.inside) found.push(`${where}: the tip runs out of the window at ${seen.box}`);
          else if (seen.covers) found.push(`${where}: the tip covers its mark`);
          if (seen.shown > 1) found.push(`${where}: ${seen.shown} tips at once`);
        }
        await page.send("Input.dispatchMouseEvent", { type: "mouseMoved", x: 2, y: 2 });
        await sleep(100);
        const left = await evaluate(`document.querySelectorAll("[data-chart-tip]").length`);
        if (left > 0) found.push(`${view} ${size.join("×")} ${theme}: the tip stays after the pointer left`);
        if (marks.length === 0) found.push(`${view} ${size.join("×")} ${theme}: no mark of a chart to hover`);
      }
      console.log(`tips: ${hovered} marks hovered, ${found.length} finding(s)`);
      return found;
    };
    const rules = async () => (await page.send("Runtime.evaluate", { expression: RULES, returnByValue: true })).result.value ?? ["the rules did not run"];
    /** What is chosen in the view: the selected row, a pressed or checked choice, in the view or its top bar (the year of "Auswertungen"). */
    const CHOSEN = `[...document.querySelectorAll(":is([data-content], header) :is([aria-selected=true], [aria-pressed=true], [aria-checked=true])")].filter((e) => !e.closest("[popover]")).map((e) => (e.getAttribute("aria-label") || e.textContent).trim().slice(0, 60)).sort().join(" | ")`;
    const SIDEWAYS = `(() => { const W = innerWidth; if (document.documentElement.scrollWidth > W + 1) return document.documentElement.scrollWidth; for (const el of document.querySelectorAll("[data-content] *")) { const r = el.getBoundingClientRect(); if (r.width > 0 && r.height > 0 && r.right > W + 1) return Math.round(r.right); } return 0; })()`;
    /** The drag of #84: a row or a period chosen, then the window from narrow to wide and back. `plant` loses the choice on the way. */
    const drag = async (plant) => {
      const found = [];
      for (const [view, row] of plant ? DRAG.views.slice(0, 1) : DRAG.views) {
        await open(`mock&${view}`, [DRAG.from, DRAG.height], "light", 1200);
        // The list of the view, not the closed list of a filter, which is a listbox too (#74).
        if (row >= 0) await evaluate(`[...document.querySelectorAll("[data-content] [role=listbox][aria-label] [role=option]")].filter((e) => !e.closest("[popover]"))[${row}]?.click()`);
        await sleep(400);
        const before = await evaluate(CHOSEN);
        const widths = [];
        for (let width = DRAG.from; width <= DRAG.to; width += DRAG.by) widths.push(width);
        let wide = null;
        for (const width of [...widths, ...[...widths].reverse()]) {
          await page.send("Emulation.setDeviceMetricsOverride", { width, height: DRAG.height, deviceScaleFactor: 1, mobile: false });
          await evaluate("new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))");
          // The plant loses the choice as a fault would: another row is chosen at the widest width.
          if (plant && width === DRAG.to) await evaluate(`[...document.querySelectorAll("[data-content] [role=listbox][aria-label] [role=option]")].find((e) => !e.closest("[popover]") && e.getAttribute("aria-selected") !== "true")?.click()`);
          const out = await evaluate(SIDEWAYS);
          if (out && !wide) wide = `${view} dragged to ${width} px: runs out sideways to ${out} px`;
        }
        await sleep(300);
        const after = await evaluate(CHOSEN);
        console.log(`drag: ${view} chosen "${before}"${after === before ? " kept" : ` became "${after}"`}`);
        if (wide) found.push(wide);
        // A view with nothing to choose (-1) is dragged for running out sideways only.
        if (!before && row >= 0) found.push(`${view}: nothing chosen before the drag`);
        else if (after !== before) found.push(`${view} dragged from ${DRAG.from} to ${DRAG.to} px and back: the choice "${before}" became "${after}"`);
      }
      return found;
    };

    if (selfTest) {
      for (const [rule, plant] of Object.entries(PLANTS)) {
        const [width, height, expected] = PLANT_SIZE[rule] ?? [1440, 900, null];
        await open("mock&view=documents", [width, height], "light");
        await page.send("Runtime.evaluate", { expression: plant });
        const found = (await page.send("Runtime.evaluate", { expression: rulesFor({ expected, reference: rule === "empty" || rule === "scrolls" || rule === "gap", blocks: PLANT_BLOCKS[rule] ?? null, columns: PLANT_COLUMNS[rule] ?? null }), returnByValue: true })).result.value ?? ["the rules did not run"];
        const ok = found.length > 0;
        console.log(`${ok ? "ok  " : "FAIL"} ${rule}${ok ? `: ${found[0]}` : " was not found"}`);
        if (!ok) findings.push(rule);
      }
      const found = await still(FLICKER);
      console.log(`${found.length > 0 ? "ok  " : "FAIL"} still${found.length > 0 ? `: ${found[0]}` : " was not found"}`);
      if (found.length === 0) findings.push("still");
      const scrolled = await scrolling(TWICE);
      console.log(`${scrolled.length > 0 ? "ok  " : "FAIL"} scrolling${scrolled.length > 0 ? `: ${scrolled[0]}` : " was not found"}`);
      if (scrolled.length === 0) findings.push("scrolling");
      const dragged = await drag(true);
      console.log(`${dragged.length > 0 ? "ok  " : "FAIL"} drag${dragged.length > 0 ? `: ${dragged[0]}` : " was not found"}`);
      if (dragged.length === 0) findings.push("drag");
      const jumped = await long(JUMP);
      console.log(`${jumped.length > 0 ? "ok  " : "FAIL"} long${jumped.length > 0 ? `: ${jumped[0]}` : " was not found"}`);
      if (jumped.length === 0) findings.push("long");
      for (const [name, plant] of [["tips out", TIP_OUT], ["tips gone", TIP_GONE]]) {
        const planted = await tips(plant);
        console.log(`${planted.length > 0 ? "ok  " : "FAIL"} ${name}${planted.length > 0 ? `: ${planted[0]}` : " was not found"}`);
        if (planted.length === 0) findings.push(name);
      }
    } else {
      findings.push(...(await still()));
      findings.push(...(await scrolling()));
      findings.push(...(await long()));
      findings.push(...(await fluid()));
      findings.push(...(await endless()));
      findings.push(...(await busyMonth()));
      findings.push(...(await twoPages()));
      findings.push(...(await tips()));
      if (process.argv.includes("--still")) {
        // Only the probe of #55, for measuring.
      } else {
      for (const view of VIEWS) {
        // One line per view, so a run that stops shows where (#105).
        console.log(`views: ${view}, ${Math.round(performance.now() / 1000)} s`);
        for (const [width, height, expected] of SIZES) {
          for (const theme of THEMES) {
            await open(`mock&${view}`, [width, height], theme, 700);
            const reference = REFERENCES.includes(`${width}×${height}`);
            const blocks = reference ? (BLOCKS[view]?.[expected] ?? null) : null;
            const columns = reference ? (COLUMNS[view]?.[expected] ?? null) : null;
            const lanes = reference ? (LANES[view]?.[expected] ?? null) : null;
            const months = reference ? (ACCOUNT_MONTHS[view]?.[expected] ?? null) : null;
            const found = (await page.send("Runtime.evaluate", { expression: rulesFor({ expected, reference, blocks, columns, lanes, months }), returnByValue: true })).result.value ?? ["the rules did not run"];
            for (const one of found) findings.push(`${view} ${width}×${height} ${theme}: ${one}`);
          }
        }
      }
      findings.push(...(await drag(false)));
      for (const view of FITTED) {
        for (const fit of FITS) {
          await open(`mock&${view}&${fit}`, [1440, 900], "light");
          for (const found of await rules()) findings.push(`${view} ${fit}: ${found}`);
        }
      }
      // A filter of Dokumente and of "Umsätze" opened, in light and dark (#74).
      for (const view of ["view=documents", "view=accounts&bookings=all"]) {
        for (const theme of THEMES) {
          await open(`mock&${view}`, [1440, 900], theme);
          await evaluate(`document.querySelector("[data-content] [role=combobox]")?.click()`);
          await sleep(300);
          const opened = await evaluate(`Boolean(document.querySelector("[role=listbox]:popover-open"))`);
          if (!opened) findings.push(`${view} ${theme}: the filter did not open its list`);
          for (const found of await rules()) findings.push(`${view} ${theme} with a filter open: ${found}`);
        }
      }
      // The picture "Zusammenhang" of an invoice paid through PayPal, opened from the detail of the document (#73).
      for (const theme of THEMES) {
        await open("mock&view=documents", [1440, 900], theme);
        await evaluate(`[...document.querySelectorAll("[data-content] [role=listbox][aria-label=Dokumente] [role=option]")].find((e) => e.textContent.includes("Rechnung Beispiel Musik"))?.click()`);
        await sleep(600);
        await evaluate(`[...document.querySelectorAll("section[aria-label=Zusammenhang] button")].find((b) => b.textContent.trim() === "Zeigen")?.click()`);
        await sleep(600);
        const cards = await evaluate(`document.querySelectorAll("dialog[open] section button[title]").length`);
        if (cards !== 7) findings.push(`documents ${theme}: the picture Zusammenhang shows ${cards} cards, 7 expected`);
        const out = await evaluate(`(() => { const d = document.querySelector("dialog[open]"); if (!d) return "no dialog"; for (const el of d.querySelectorAll("*")) { const r = el.getBoundingClientRect(); if (r.width > 0 && r.right > d.getBoundingClientRect().right + 1) return "runs out of its dialog to " + Math.round(r.right) + " px"; } return d.scrollWidth > d.clientWidth + 1 ? "scrolls sideways" : ""; })()`);
        if (out) findings.push(`documents ${theme}, Zusammenhang: ${out}`);
        for (const found of await rules()) findings.push(`documents ${theme} with Zusammenhang open: ${found}`);
      }
      for (const view of LISTS) {
        for (const state of STATES) {
          await open(`mock=${state}&${view}`, [1440, 900], "light", state === "slow" ? 600 : 900);
          for (const found of await rules()) findings.push(`${view} ${state}: ${found}`);
        }
      }
      }
    }
  } finally {
    page?.close();
    browser.kill();
    await server.close();
    await sleep(300);
    // The browser may still write into its profile for a moment after it was ended.
    rmSync(profile, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
  }
  const seconds = Math.round((Date.now() - started) / 1000);
  for (const finding of findings) console.log(finding);
  console.log(`${findings.length} finding(s), ${seconds} s`);
  process.exit(findings.length > 0 ? 1 : 0);
}

await main();
