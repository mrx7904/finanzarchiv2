// The probes of the check of the views: each opens a view of the stand-in of the core, acts as the owner would and
// gives back its findings, each one sentence. `plant` is the fault the self-test hands a probe to find.
import { DRAG, AMOUNT_CHARTS } from "./tables.mjs";
import { sleep } from "./browser.mjs";
import { RUNS_OUT } from "./rules.mjs";

/**
 * A question of "Prüfen" at 1600 × 900 with the scroll bars shown, counted over 3 seconds. A page that flickers asks
 * the core again and again, a page that stands asks once per page and size.
 */
const STILL = { size: [1600, 900], seconds: 3, most: 2 };
/** A document of 32 pages at 100 %, the pages asked after opening and while scrolling to the last. */
const SCROLLING = { pages: 32, most: 4 };
/** Dokumente with 5,000 invented rows opens within `openMs` and scrolls without a frame over `frameMs`. */
const FLUID = { rows: 5000, openMs: 300, frameMs: 50 };
/**
 * The category of a booking opened with its 28 invented categories, scrolled to the middle, the pointer moved onto a
 * row there. The list stays where it was scrolled, by at most `moves` px after `waitMs`, and End still scrolls the last
 * row into the list.
 */
const LONG = { least: 20, waitMs: 200, moves: 2 };
/**
 * In "Auswertungen" at the reference sizes of S, M and L and in "Umsätze" at M, the pointer on the first and the last
 * mark of every chart with an amount. Each shows within `waitMs` one tip with an amount in euros, inside the window,
 * beside its mark and never on it, and the tip goes when the pointer leaves the chart.
 */
const TIPS = { waitMs: 400, places: [["view=evaluations", [1280, 832], "light"], ["view=evaluations", [2560, 1440], "dark"], ["view=evaluations", [3840, 2160], "light"], ["view=accounts&bookings=all", [2560, 1440], "dark"]] };
export const DOCUMENT_ROWS = "[data-content] [role=listbox][aria-label=Dokumente] [role=option]";
/** The script that clicks the button or option of a text or a label. */
export const clickScript = (text) => `[...document.querySelectorAll("button, [role=option]")].find((b) => b.textContent.trim() === ${JSON.stringify(text)} || b.getAttribute("aria-label") === ${JSON.stringify(text)})?.click()`;

export async function pageAskedOnce({ open, evaluate }, plant) {
  const found = [];
  for (const [view, steps] of [
    ["view=review", [clickScript("Der Reihe nach prüfen")]],
    ["view=documents", [`document.querySelector("${DOCUMENT_ROWS}")?.click()`, ...Array(5).fill(clickScript("Größer"))]],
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
    const most = STILL.most + (view === "view=documents" ? await evaluate(`document.querySelectorAll("${DOCUMENT_ROWS}").length`) : 0);
    console.log(`still: ${view} ${calls} call(s) of page_image in ${STILL.seconds} s, at most ${most}`);
    if (calls > most) found.push(`${view} ${STILL.size.join("×")}: ${calls} calls of page_image in ${STILL.seconds} s, at most ${most}`);
  }
  // A page that cannot be rendered says so in its box.
  await open("mock=nopage&view=documents", STILL.size, "light");
  await evaluate(`document.querySelector("${DOCUMENT_ROWS}")?.click()`);
  await sleep(400);
  if (!(await evaluate(`[...document.querySelectorAll("[data-content] span")].some((e) => e.textContent === "Keine Vorschau" && e.getBoundingClientRect().width > 40)`))) found.push("view=documents nopage: no \"Keine Vorschau\" for a page that cannot be rendered");
  return found;
}
export async function pagesAskedWhileScrolling({ open, evaluate }, plant) {
  await open("mock&view=documents", STILL.size, "light");
  await evaluate(`[...document.querySelectorAll("[role=option]")].find((e) => e.textContent.includes("Jahresauszug"))?.click()`);
  await sleep(400);
  await evaluate("window.__asked.length = 0");
  for (let step = 0; step < 3; step += 1) {
    await evaluate(clickScript("Größer"));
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
}
export async function fluid({ open, evaluate }) {
  await open(`mock&rows=${FLUID.rows}&view=start`, [1440, 900], "light", 1500);
  const opened = await evaluate(`(async () => {
    const go = [...document.querySelectorAll("button, a")].find((e) => e.textContent.trim() === "Dokumente");
    const started = performance.now();
    go?.click();
    while (!document.querySelector("${DOCUMENT_ROWS}") && performance.now() - started < 10000) await new Promise((r) => requestAnimationFrame(r));
    await new Promise((r) => requestAnimationFrame(r));
    return Math.round(performance.now() - started);
  })()`);
  const frame = await evaluate(`(async () => {
    const list = document.querySelector("${DOCUMENT_ROWS}")?.closest(".overflow-y-auto");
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
    return end.includes("${FLUID.rows}") ? Math.round(worst) : -1;
  })()`);
  // End leads to the last of all rows, not to the last row drawn.
  const end = await evaluate(`(async () => {
    const first = document.querySelector("${DOCUMENT_ROWS}");
    first?.click();
    first?.focus();
    await new Promise((r) => setTimeout(r, 100));
    document.activeElement?.dispatchEvent(new KeyboardEvent("keydown", { key: "End", bubbles: true }));
    await new Promise((r) => setTimeout(r, 400));
    return document.querySelector("[data-content] [role=listbox][aria-label=Dokumente] [aria-selected=true]")?.textContent ?? "";
  })()`);
  const found = [];
  if (!String(end).includes(String(FLUID.rows))) found.push(`documents ${FLUID.rows} rows: End chose "${String(end).slice(0, 40)}", not the last row`);
  console.log(`fluid: Dokumente with ${FLUID.rows} rows opened in ${opened} ms, at most ${FLUID.openMs}, the longest frame while scrolling ${frame} ms, at most ${FLUID.frameMs}`);
  if (opened > FLUID.openMs) found.push(`documents ${FLUID.rows} rows: opened in ${opened} ms, at most ${FLUID.openMs}`);
  if (typeof frame !== "number" || frame < 0 || frame > FLUID.frameMs) found.push(`documents ${FLUID.rows} rows: a frame of ${frame} ms while scrolling, at most ${FLUID.frameMs}`);
  return found;
}
/** At XL a statement of three pages shows two side by side, each asked once, beside one call per small image of the list. */
export async function twoPages({ open, evaluate }) {
  await open("mock&view=documents&focus=3", [5120, 1440], "light", 600);
  // The calls are counted from the load of the page on, the reload of `open` gives a fresh count.
  await sleep(2500);
  const calls = await evaluate("window.__calls.page_image ?? 0");
  const thumbs = await evaluate(`document.querySelectorAll("${DOCUMENT_ROWS}").length`);
  const pages = await evaluate(`document.querySelectorAll('[data-block="page"] img').length`);
  console.log(`two pages: ${pages} pages shown, ${calls} call(s) of page_image after opening, at most ${2 + thumbs}`);
  const found = [];
  if (pages !== 2) found.push(`documents XL: ${pages} pages side by side, 2 expected`);
  if (calls > 2 + thumbs) found.push(`documents XL: ${calls} calls of page_image, at most ${2 + thumbs}`);
  return found;
}
/** A month of 400 bookings scrolls in its column without a frame over 50 ms. */
export async function busyMonth({ open, evaluate }) {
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
}
/** "Umsätze" loads its next months as the list scrolls to its end, until all 306 bookings of the stand-in show. */
export async function endless({ open, evaluate }) {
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
}
export async function categoryListKeepsItsPlace({ open, evaluate }, plant) {
  await open("mock&view=accounts&bookings=all", [1440, 900], "light", 1500);
  // The first booking of the months side by side, never a row of an opened list.
  await evaluate(`[...document.querySelectorAll("[data-content] [role=listbox][aria-label] [role=option]")].find((e) => !e.closest("[popover]"))?.click()`);
  await sleep(400);
  // The field "Kategorie" of the booking's detail: the last one so named, after the filter of the list.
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
}
export async function tips({ open, evaluate, send }, plant) {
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
      await send("Input.dispatchMouseEvent", { type: "mouseMoved", x: mark.x, y: mark.y });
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
    await send("Input.dispatchMouseEvent", { type: "mouseMoved", x: 2, y: 2 });
    await sleep(100);
    const left = await evaluate(`document.querySelectorAll("[data-chart-tip]").length`);
    if (left > 0) found.push(`${view} ${size.join("×")} ${theme}: the tip stays after the pointer left`);
    if (marks.length === 0) found.push(`${view} ${size.join("×")} ${theme}: no mark of a chart to hover`);
  }
  console.log(`tips: ${hovered} marks hovered, ${found.length} finding(s)`);
  return found;
}
/** What is chosen in the view: the selected row, a pressed or checked choice, in the view or its top bar (the year of "Auswertungen"). */
const CHOSEN_SCRIPT = `[...document.querySelectorAll(":is([data-content], header) :is([aria-selected=true], [aria-pressed=true], [aria-checked=true])")].filter((e) => !e.closest("[popover]")).map((e) => (e.getAttribute("aria-label") || e.textContent).trim().slice(0, 60)).sort().join(" | ")`;
const SIDEWAYS_SCRIPT = `(() => { const W = innerWidth; if (document.documentElement.scrollWidth > W + 1) return document.documentElement.scrollWidth; const outside = ${RUNS_OUT}(document.querySelector("[data-content]"), W); return outside ? Math.round(outside.getBoundingClientRect().right) : 0; })()`;
/** A row or a period chosen, then the window from narrow to wide and back. `plant` loses the choice on the way. */
export async function drag({ open, evaluate, send }, plant) {
  const found = [];
  for (const [view, row] of plant ? DRAG.views.slice(0, 1) : DRAG.views) {
    await open(`mock&${view}`, [DRAG.from, DRAG.height], "light", 1200);
    // The list of the view, not the closed list of a filter, which is a listbox too.
    if (row >= 0) await evaluate(`[...document.querySelectorAll("[data-content] [role=listbox][aria-label] [role=option]")].filter((e) => !e.closest("[popover]"))[${row}]?.click()`);
    await sleep(400);
    const before = await evaluate(CHOSEN_SCRIPT);
    const widths = [];
    for (let width = DRAG.from; width <= DRAG.to; width += DRAG.by) widths.push(width);
    let wide = null;
    for (const width of [...widths, ...[...widths].reverse()]) {
      await send("Emulation.setDeviceMetricsOverride", { width, height: DRAG.height, deviceScaleFactor: 1, mobile: false });
      await evaluate("new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))");
      // The plant loses the choice as a fault would: another row is chosen at the widest width.
      if (plant && width === DRAG.to) await evaluate(`[...document.querySelectorAll("[data-content] [role=listbox][aria-label] [role=option]")].find((e) => !e.closest("[popover]") && e.getAttribute("aria-selected") !== "true")?.click()`);
      const out = await evaluate(SIDEWAYS_SCRIPT);
      if (out && !wide) wide = `${view} dragged to ${width} px: runs out sideways to ${out} px`;
    }
    await sleep(300);
    const after = await evaluate(CHOSEN_SCRIPT);
    console.log(`drag: ${view} chosen "${before}"${after === before ? " kept" : ` became "${after}"`}`);
    if (wide) found.push(wide);
    // A view with nothing to choose (-1) is dragged for running out sideways only.
    if (!before && row >= 0) found.push(`${view}: nothing chosen before the drag`);
    else if (after !== before) found.push(`${view} dragged from ${DRAG.from} to ${DRAG.to} px and back: the choice "${before}" became "${after}"`);
  }
  return found;
}

/** Konten with the depot chosen: its values with their days, the middle one changed, the newest removed. */
const DEPOT = { view: "mock&view=accounts&account=6", size: [1440, 900], waitMs: 300, changed: "1.870,00" };
const typeScript = (value) => `(() => { const input = document.querySelector("dialog[open] input[inputmode=decimal]"); Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(input, ${JSON.stringify(value)}); input.dispatchEvent(new Event("input", { bubbles: true })); })()`;
const dialogButtonScript = (text) => `[...document.querySelectorAll("dialog[open] button")].find((b) => b.textContent.trim() === ${JSON.stringify(text)})?.click()`;

/** A "Nein" to a proposed deposit takes it from the list, and its "Rückgängig" puts it back. */
async function neinTakenBack(evaluate, act) {
  const asked = () => evaluate(`document.querySelectorAll("[data-deposit]").length`);
  const press = (within, text) => `[...document.querySelectorAll("${within} button")].find((b) => b.textContent.trim() === "${text}")?.click()`;
  const before = await asked();
  await act(press("[data-deposit]", "Nein"));
  const declined = await asked();
  await act(press("[data-answered]", "Rückgängig"));
  const after = await asked();
  console.log(`depot: ${before} deposits asked, after a Nein ${declined}, after its Rückgängig ${after}`);
  return before > 0 && declined === before - 1 && after === before ? [] : [`depot: ${before} deposits asked, after a Nein ${declined} and after its Rückgängig ${after}`];
}

/**
 * The window test of a depot's values: three values stand with their days, newest first; the middle one changed to
 * another amount stands changed, and once the newest is removed the balance of the depot's row is the changed one.
 */
export async function depotValues({ open, evaluate }, plant) {
  await open(DEPOT.view, DEPOT.size, "light");
  if (plant) await evaluate(plant);
  const rows = () => evaluate(`[...document.querySelectorAll("[data-depot-value]")].map((row) => row.dataset.depotValue + " " + row.lastElementChild.textContent.trim())`);
  const balance = () => evaluate(`[...document.querySelectorAll("[data-account]")].find((row) => row.textContent.includes("Fondsdepot"))?.lastElementChild.textContent.trim()`);
  const act = async (script) => {
    await evaluate(script);
    await sleep(DEPOT.waitMs);
  };
  const found = [];
  found.push(...(await neinTakenBack(evaluate, act)));
  const listed = await rows();
  if (listed.length !== 3 || [...listed].sort().reverse().join() !== listed.join()) found.push(`depot: ${listed.length} values, not three newest first: ${listed.join(", ")}`);
  const [newest, middle] = listed.map((row) => row.split(" ")[0]);
  await act(`document.querySelector('[data-depot-value="${middle}"]')?.click()`);
  await act(typeScript(DEPOT.changed));
  await act(dialogButtonScript("Sichern"));
  const changed = await rows();
  if (!changed.includes(`${middle} ${DEPOT.changed} €`)) found.push(`depot: the value of ${middle} was changed to ${DEPOT.changed} €, the list shows ${changed.join(", ")}`);
  await act(`document.querySelector('[data-depot-value="${newest}"]')?.click()`);
  await act(dialogButtonScript("Entfernen"));
  const left = await rows();
  const shown = await balance();
  console.log(`depot: ${listed.length} values, after the change and the removal ${left.length}, the balance ${shown}`);
  if (left.length !== 2 || left.some((row) => row.startsWith(newest))) found.push(`depot: after removing ${newest} the list shows ${left.join(", ")}`);
  if (shown !== `${DEPOT.changed} €`) found.push(`depot: after removing the newest value the balance shows ${shown}, not ${DEPOT.changed} €`);
  return found;
}
