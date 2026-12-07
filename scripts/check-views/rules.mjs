// The rules of the views, run in the page as one script (knowledge/decision-views.md). Each finding is one sentence.
import { AMOUNT_CHARTS, CHART_COLORS, MONTH_ROW_MOST, ROW_MOST, WORDS } from "./tables.mjs";

const stepRule = ({ expected }) => `  if (${JSON.stringify(expected)} && content && content.dataset.step !== ${JSON.stringify(expected)}) out.push("the step is " + content.dataset.step + ", the table of #84 gives ${expected}");`;

/** No row of a list, a table or a month wider than its greatest width. */
const rowWidthRules = () => `  const widest = (selector) => Math.max(0, ...[...(content ? content.querySelectorAll(selector) : [])].filter((e) => !e.closest("[popover]")).map((e) => e.getBoundingClientRect().width));
  const listRow = widest("[role=option], li");
  if (listRow > ${ROW_MOST.list} + 1) out.push("a row of a list is " + Math.round(listRow) + " px wide, at most ${ROW_MOST.list}");
  const tableRow = widest("tr, [role=row]");
  if (tableRow > ${ROW_MOST.table} + 1) out.push("a row of a table is " + Math.round(tableRow) + " px wide, at most ${ROW_MOST.table}");
  const monthRow = widest("[data-month-column] [role=option]");
  if (monthRow > ${MONTH_ROW_MOST} + 1) out.push("a row of a month is " + Math.round(monthRow) + " px wide, at most ${MONTH_ROW_MOST}");`;

const monthColumnRule = ({ columns }) => `  if (${JSON.stringify(columns)} !== null && content) {
    const counted = Number(content.querySelector("[data-columns]")?.dataset.columns ?? 0);
    if (counted !== ${JSON.stringify(columns)}) out.push(counted + " months side by side, the table of #87 gives ${columns}");
  }`;

/** The line of time of Start: its lanes, today at about a third, a calm S, no two entries over each other. */
const timelineRules = ({ expected, reference, lanes }) => `  const line = content && content.querySelector("figure[data-chart=timeline]");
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
  }`;

const linePanelRule = () => `  for (const panel of content ? content.querySelectorAll("[data-block=line]") : []) {
    const bottom = panel.getBoundingClientRect().bottom;
    const lowest = Math.max(bottom, ...[...panel.querySelectorAll("*")].map((e) => e.getBoundingClientRect()).filter((r) => r.width > 0 && r.height > 0).map((r) => r.bottom));
    if (lowest > bottom + 1) { out.push("the line runs out of its panel by " + Math.round(lowest - bottom) + " px"); break; }
  }`;

/** Konten: no gap at the bottom, the months of each step, one line per account at S. */
const accountRules = ({ expected, reference, months }) => `  const steppedBox = content && content.querySelector("[data-steps]");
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
  }`;

/** Steuern: the notice stands in sight at every step. */
const taxNoticeRule = () => `  if (content && content.querySelector("[data-taxes]")) {
    const notice = content.querySelector("[data-notice]");
    const box = notice && notice.getBoundingClientRect();
    if (!notice || !notice.textContent.includes("Keine Steuerberatung")) out.push("Steuern shows no notice that it is no tax advice");
    else if (box.top < 0 || box.bottom > H || box.height === 0) out.push("the notice of Steuern is out of sight");
  }`;

const scrollRule = ({ reference }) => `  const stepped = content && content.querySelector("[data-steps]");
  if (${reference} && stepped && stepped.scrollHeight > stepped.clientHeight + 1) out.push("the view scrolls at its reference size by " + (stepped.scrollHeight - stepped.clientHeight) + " px");`;

const blockRule = ({ blocks }) => `  if (${JSON.stringify(blocks)} && content) {
    const shown = [...content.querySelectorAll("[data-block]")].map((b) => b.dataset.block).sort().join(" ");
    const wanted = [...${JSON.stringify(blocks ?? [])}].sort().join(" ");
    if (shown !== wanted) out.push("the blocks are [" + shown + "], the table gives [" + wanted + "]");
  }`;

/** A view in steps leaves at most a third of its width empty. */
const emptyRightRule = ({ reference }) => `  if (${reference} && content && content.querySelector("[data-steps]")) {
    const box = content.getBoundingClientRect();
    const right = Math.max(box.left, ...[...content.querySelectorAll("*")].map((e) => e.getBoundingClientRect()).filter((r) => r.width > 0 && r.height > 0).map((r) => r.right));
    if (right - box.left < (box.width * 2) / 3) out.push("the view leaves " + Math.round(box.right - right) + " px of " + Math.round(box.width) + " empty at the right");
  }`;

/** A chart with an amount has an axis, a chart shows only the colors it may. */
const chartRules = () => `  if (content) {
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
  }`;

/**
 * A function of the page that gives the first element of the content ending right of the window, or null. What lies in
 * a part that scrolls sideways and itself ends inside the window is cut by that part and runs out of nothing.
 */
export const RUNS_OUT = `((content, W) => {
    const cut = (el) => {
      for (let p = el.parentElement; p && p !== content; p = p.parentElement) if (/(auto|scroll)/.test(getComputedStyle(p).overflowX) && p.getBoundingClientRect().right <= W + 1) return true;
      return false;
    };
    for (const el of content ? content.querySelectorAll("*") : []) {
      const r = el.getBoundingClientRect();
      if (r.width > 0 && r.height > 0 && r.right > W + 1 && !cut(el)) return el;
    }
    return null;
  })`;

const sidewaysRule = () => `  if (document.documentElement.scrollWidth > W + 1) out.push("runs out sideways: the page is " + document.documentElement.scrollWidth + " px wide");
  const outside = ${RUNS_OUT}(content, W);
  if (outside) out.push("runs out sideways: " + outside.tagName.toLowerCase() + " ends at " + Math.round(outside.getBoundingClientRect().right) + " px");`;

const coveredRule = () => `  const clipped = (el, x, y) => {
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
    // An opened list lies over the view on purpose, as a menu does.
    if (hit && hit.closest("[popover]:popover-open") && !el.closest("[popover]")) continue;
    if (hit && !el.contains(hit) && !hit.contains(el) && !underSticky(hit)) out.push("covered: " + (el.getAttribute("aria-label") || el.textContent || el.tagName).trim().slice(0, 40));
  }`;

/** The content starts in the upper quarter at 1440 × 900. */
const lateContentRule = () => `  // An empty state is the one thing that stands in the middle (rule 4 of knowledge/decision-views.md).
  if (W === 1440 && H === 900 && content && !content.querySelector("[data-empty]")) {
    const first = [...content.querySelectorAll("section, nav, form, .rounded-panel, [role=listbox], p, h2, [role=status]")].find((e) => e.getBoundingClientRect().height > 0);
    if (first && first.getBoundingClientRect().top > H / 4) out.push("the content starts at " + Math.round(first.getBoundingClientRect().top) + " px");
  }`;

const readValueRule = () => `  for (const value of document.querySelectorAll("[data-read-value]")) {
    const r = value.getBoundingClientRect();
    if (r.height === 0 && r.width === 0) continue;
    if (r.width < 48 || value.scrollWidth > value.clientWidth + 1) out.push("a value cut to " + Math.round(r.width) + " px: " + value.textContent.trim().slice(0, 30));
  }`;

const topBarRule = () => `  const header = document.querySelector("header");
  const primaries = header ? header.querySelectorAll("button[data-kind=primary]").length : 0;
  if (primaries > 1) out.push(primaries + " primary buttons in the top bar");`;

const nativeSelectRule = () => `  if (document.querySelector("select")) out.push("a native select, drawn by the system");`;

const stateWordRule = () => `  const words = ${JSON.stringify(WORDS)};
  for (const capsule of document.querySelectorAll("[data-state]")) {
    const word = capsule.textContent.trim();
    if (!words.includes(word)) out.push("a state word outside rule 11: " + word);
  }`;

const RULES = [stepRule, rowWidthRules, monthColumnRule, timelineRules, linePanelRule, accountRules, taxNoticeRule, scrollRule, blockRule, emptyRightRule, chartRules, sidewaysRule, coveredRule, lateContentRule, readValueRule, topBarRule, nativeSelectRule, stateWordRule];

/** The script of every rule. `expected` is the step the size gives, `reference` whether it is the size of a draft. */
export const rulesFor = ({ expected = null, reference = false, blocks = null, columns = null, lanes = null, months = null } = {}) => {
  const options = { expected, reference, blocks, columns, lanes, months };
  return `(() => {
  const out = [];
  const W = innerWidth, H = innerHeight;
  const content = document.querySelector("[data-content]");
${RULES.map((rule) => rule(options)).join("\n")}
  return out;
})()`;
};
