// The check of the views (#51, knowledge/decision-views.md): every view and sub page of the app, with the stand-in of
// the core (src/dev/mock.ts, invented data), in light and dark at 960 × 600, 1440 × 900 and 2560 × 1440, and every
// list empty, failing and loading. It fails when something runs out of the window sideways, a control is covered, the
// content starts below a quarter of the height at 1440 × 900 (rule 4), the top bar holds more than one primary button
// (rule 2), or a state word is not one of rule 11. `--self-test` plants one fault per rule and fails unless each is
// found. It drives the Edge or Chrome of the system over the DevTools protocol, so no package is added.
//
//   npm run check:views
//   npm run check:views -- --self-test
//   npm run check:views -- --still        only the probes of #55 and #56
import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { createServer } from "vite";

const SIZES = [
  [960, 600],
  [1440, 900],
  [2560, 1440],
];
const THEMES = ["light", "dark"];
const VIEWS = [
  "view=documents",
  "view=documents&drop",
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
  "view=taxes",
  "view=chat",
  ...["ordner", "postfaecher", "namen", "kategorien", "partner", "modell", "archiv", "darstellung", "ueber"].map((page) => `view=settings&page=${page}`),
];
const LISTS = ["view=documents", "view=documents&orders", "view=review", "view=accounts", "view=accounts&bookings=all"];
const STATES = ["empty", "error", "slow"];
/** What the owner fits (#53): the rail, a column folded, the sizes Klein and Groß, on the views with columns. */
const FITS = ["rail", "fold", "size=klein", "size=gross"];
const FITTED = ["view=documents", "view=accounts&bookings=all", "view=review", "view=evaluations", "view=chat"];
/** The words of rule 11, "ohne Bank" that #48 added for an account without a balance of its bank, "gestiegen" of #52, the payment of an invoice of #63. */
const WORDS = ["prüfen", "doppelt?", "fehlt", "bestätigt", "stimmt", "vollständig", "gelesen", "läuft", "beendet", "ohne Bank", "gestiegen", "bezahlt", "offen", "überfällig"];

/** Runs in the page: every rule, each finding one sentence. */
const RULES = `(() => {
  const out = [];
  const W = innerWidth, H = innerHeight;
  const content = document.querySelector("[data-content]");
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
  for (const el of document.querySelectorAll("button, [role=option], input, select, a[href]")) {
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

/** One fault per rule, planted into the page of Dokumente for the self-test. */
const PLANTS = {
  sideways: `document.querySelector("[data-content]").append(Object.assign(document.createElement("div"), { style: "width:4000px;height:10px" }))`,
  covered: `(() => { const b = [...document.querySelectorAll("[data-content] button, [data-content] [role=option]")].find((e) => e.getBoundingClientRect().width > 8); const r = b.getBoundingClientRect(); document.body.append(Object.assign(document.createElement("div"), { style: "position:fixed;z-index:50;left:" + r.left + "px;top:" + r.top + "px;width:" + r.width + "px;height:" + r.height + "px;background:red" })); })()`,
  late: `document.querySelector("[data-content]").prepend(Object.assign(document.createElement("div"), { style: "height:400px;flex:none" }))`,
  primary: `(() => { const h = document.querySelector("header"); for (let i = 0; i < 2; i += 1) { const b = document.createElement("button"); b.dataset.kind = "primary"; b.textContent = "Mehr"; h.append(b); } })()`,
  select: `document.querySelector("[data-content]").append(document.createElement("select"))`,
  word: `(() => { const s = document.createElement("span"); s.dataset.state = ""; s.textContent = "erledigt"; document.querySelector("[data-content]").append(s); })()`,
};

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

function browserPath() {
  const candidates = [
    process.env.CHECK_VIEWS_BROWSER,
    "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
    "C:/Program Files/Microsoft/Edge/Application/msedge.exe",
    "C:/Program Files/Google/Chrome/Application/chrome.exe",
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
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
    /** The probe of #64: "Umsätze" loads its next rows as the list scrolls to its end, until all show. */
    const endless = async () => {
      await open("mock&view=accounts&bookings=all", [1440, 900], "light", 1500);
      const line = await evaluate(`(async () => {
        const section = document.querySelector('section[aria-label="Umsätze"]');
        const list = section?.querySelector('[role=listbox][aria-label="Umsätze"]')?.parentElement;
        for (let step = 0; step < 30 && list; step += 1) {
          list.scrollTop = list.scrollHeight;
          await new Promise((r) => setTimeout(r, 120));
        }
        return [...(section?.querySelectorAll("span") ?? [])].find((s) => /Buchungen/.test(s.textContent))?.textContent ?? "";
      })()`);
      console.log(`endless: "${line}"`);
      return String(line).startsWith("306 Buchungen") ? [] : [`bookings: scrolled to the end, the count reads "${line}"`];
    };
    const rules = async () => (await page.send("Runtime.evaluate", { expression: RULES, returnByValue: true })).result.value ?? ["the rules did not run"];

    if (selfTest) {
      for (const [rule, plant] of Object.entries(PLANTS)) {
        await open("mock&view=documents", [1440, 900], "light");
        await page.send("Runtime.evaluate", { expression: plant });
        const found = await rules();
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
    } else {
      findings.push(...(await still()));
      findings.push(...(await scrolling()));
      findings.push(...(await fluid()));
      findings.push(...(await endless()));
      if (process.argv.includes("--still")) {
        // Only the probe of #55, for measuring.
      } else {
      for (const view of VIEWS) {
        for (const size of SIZES) {
          for (const theme of THEMES) {
            await open(`mock&${view}`, size, theme);
            for (const found of await rules()) findings.push(`${view} ${size.join("×")} ${theme}: ${found}`);
          }
        }
      }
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
    rmSync(profile, { recursive: true, force: true });
  }
  const seconds = Math.round((Date.now() - started) / 1000);
  for (const finding of findings) console.log(finding);
  console.log(`${findings.length} finding(s), ${seconds} s`);
  process.exit(findings.length > 0 ? 1 : 0);
}

await main();
