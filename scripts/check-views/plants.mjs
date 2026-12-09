// The faults the self-test of the check of the views plants: one per rule of the page, one per probe.
import { MONTH_ROW_MOST, ROW_MOST } from "./tables.mjs";

/** One fault per rule, planted into the page of Dokumente for the self-test. */
export const PLANTS = {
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
/** A table wider than the window in a panel that scrolls sideways and ends inside it, which runs out of nothing. */
export const SCROLLS_INSIDE = `(() => { const p = document.createElement("section"); p.style.cssText = "overflow-x:auto;width:400px;flex:none"; p.append(Object.assign(document.createElement("div"), { style: "width:4000px;height:10px" })); document.querySelector("[data-content]").append(p); })()`;
/** The size a plant is tried at: the size of the rule it breaks. */
export const PLANT_SIZE = { step: [2560, 1440, "S"], empty: [2560, 1440, "M"], scrolls: [2560, 1440, "M"], gap: [2560, 1440, "M"], line: [1280, 832, "S"] };
/** The blocks a plant is held against. */
export const PLANT_BLOCKS = { blocks: [] };
/** The months a plant is held against. */
export const PLANT_COLUMNS = { columns: 3 };

/** A page that asks for a page image every 50 ms, for the probe of the page asked once. */
export const FLICKER = `setInterval(() => window.__TAURI_INTERNALS__.invoke("page_image", { document: 2, page: 1, width: 640 }), 50)`;
/** A page image asked twice at one width, for the probe of the pages asked while scrolling. */
export const TWICE = "window.__asked.push(window.__asked.find((key) => key.startsWith(\"6:\")))";
/** The list of categories scrolled back to its top when the pointer moves on a row. */
export const JUMP = `document.querySelector("[role=listbox]:popover-open").addEventListener("mousemove", (event) => { event.currentTarget.scrollTop = 0; })`;
/** A tip pushed out of the window, and no tip at all. */
export const TIP_OUT = `document.head.append(Object.assign(document.createElement("style"), { textContent: "[data-chart-tip] { left: -400px !important; }" }))`;
export const TIP_GONE = `document.head.append(Object.assign(document.createElement("style"), { textContent: "[data-chart-tip] { display: none !important; }" }))`;
/** A depot whose removed value comes back, for the probe of its values. */
export const VALUE_STAYS = `(() => { const internals = window.__TAURI_INTERNALS__; const invoke = internals.invoke; internals.invoke = (command, args) => (command === "remove_depot_value" ? Promise.resolve(null) : invoke(command, args)); })()`;
