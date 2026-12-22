// The check of the views (knowledge/decision-views.md): every view and sub page of the app, with the stand-in of the
// core (src/dev/mock.ts, invented data), in light and dark at 960 × 600, 1440 × 900 and the eight sizes from a MacBook
// Air 13 to a wide 5K screen, and every list empty, failing and loading. It fails when something runs out of the window
// sideways, a control is covered, the content starts below a quarter of the height at 1440 × 900 (rule 4), the top bar
// holds more than one primary button (rule 2), a state word is not one of rule 11, a view takes another step than the
// table of the sizes gives, a row of a list or a table grows beyond its greatest width (`--row-most`,
// `--table-row-most` of tokens.css), a view built in steps leaves more than a third of its width empty at its reference
// size, a chart with an amount has no axis, a chart shows a color outside the ramp, the three states and the lines of
// the panel, a read value is cut beside its mark and its buttons, a payment of the days ahead on Start runs out of them or lies
// over another, or a mark of a chart in "Auswertungen" shows no tip with its amount on hover, or a tip that runs out of the window, covers
// its mark or stays. It drags the window from 1,280 to 5,120 px and back in steps of 40 px and fails when a view loses
// what was chosen or runs out sideways on the way. `--self-test` plants one fault per rule and fails unless each is
// found. The browser is found and driven by `check-views/browser.mjs`. A script that fails in the page fails the probe
// that ran it, and a token of the row width that tokens.css lacks ends the check before it starts.
//
//   npm run check:views
//   npm run check:views -- --self-test
//   npm run check:views -- --still        every probe, without the views at every size, their fits, filters and states
import { spawn } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { createServer } from "vite";
import { browserPath, connect, launchArguments, pageValue, sleep } from "./check-views/browser.mjs";
import { FLICKER, JUMP, VALUE_STAYS, PLANT_BLOCKS, PLANT_COLUMNS, PLANT_SIZE, PLANTS, SCROLLS_INSIDE, TIP_GONE, TIP_OUT, TWICE } from "./check-views/plants.mjs";
import { busyMonth, categoryListKeepsItsPlace, depotValues, DOCUMENT_ROWS, drag, endless, fluid, pageAskedOnce, pagesAskedWhileScrolling, tips, twoPages } from "./check-views/probes.mjs";
import { rulesFor } from "./check-views/rules.mjs";
import { ACCOUNT_MONTHS, BLOCKS, COLUMNS, FITS, FITTED, LISTS, MISSING_TOKENS, REFERENCES, SIZES, STATES, THEMES, VIEWS } from "./check-views/tables.mjs";

const VITE_PORT = 1431;
const DEVTOOLS_PORT = 9333;
/** How often and how long the browser is asked whether it listens yet. */
const BROWSER_TRIES = 50;
const BROWSER_WAIT_MS = 200;
const RULES = rulesFor();

async function main() {
  const selfTest = process.argv.includes("--self-test");
  if (MISSING_TOKENS.length > 0) {
    console.error(`src/ui/tokens.css lacks ${MISSING_TOKENS.join(" and ")}, the rules of the row width cannot run.`);
    process.exit(1);
  }
  const executable = browserPath();
  if (!executable) {
    console.error("Kein Edge oder Chrome gefunden, CHECK_VIEWS_BROWSER setzen.");
    process.exit(1);
  }
  const server = await createServer({ server: { port: VITE_PORT, strictPort: true }, logLevel: "error" });
  await server.listen();
  const profile = mkdtempSync(path.join(tmpdir(), "check-views-"));
  const root = process.getuid?.() === 0;
  const browser = spawn(executable, launchArguments({ port: DEVTOOLS_PORT, profile, root }), { stdio: "ignore" });
  let page;
  const started = Date.now();
  const findings = [];
  try {
    page = await connect(await pageTarget());
    await page.send("Page.enable");
    const session = sessionOf(page);
    findings.push(...(selfTest ? await plantsFound(session) : await checkAll(session)));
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

/** The address of the page of the browser, once it listens. */
async function pageTarget() {
  let target = null;
  for (let tries = 0; tries < BROWSER_TRIES && !target; tries += 1) {
    await sleep(BROWSER_WAIT_MS);
    try {
      const listed = await (await fetch(`http://127.0.0.1:${DEVTOOLS_PORT}/json/list`)).json();
      target = listed.find((entry) => entry.type === "page");
    } catch {
      // The browser is not listening yet.
    }
  }
  if (!target) throw new Error("Der Browser antwortet nicht.");
  return target.webSocketDebuggerUrl;
}

/** What a probe needs of the page: open a view, run a script in it, send a command of DevTools, run the rules. */
function sessionOf(page) {
  const evaluate = async (expression) => pageValue(await page.send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true }));
  const open = async (query, [width, height], theme, settle = 900) => {
    await page.send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false });
    await page.send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-color-scheme", value: theme }] });
    const loaded = page.once("Page.loadEventFired");
    await page.send("Page.navigate", { url: `http://localhost:${VITE_PORT}/?${query}` });
    await loaded;
    await sleep(settle);
    // Under load a view may still measure itself: wait until the size of the content stands for two frames.
    await evaluate(`new Promise((done) => { let last = ""; let still = 0; const look = (tries) => { const c = document.querySelector("[data-content]"); const now = c ? [...c.querySelectorAll("[data-block], figure")].map((e) => Math.round(e.getBoundingClientRect().height)).join(",") : ""; still = now === last ? still + 1 : 0; last = now; if (still >= 2 || tries > 60) done(); else requestAnimationFrame(() => look(tries + 1)); }; requestAnimationFrame(() => look(0)); })`);
  };
  const runRules = async (expression = RULES) => {
    const found = await evaluate(expression);
    if (!Array.isArray(found)) throw new Error("the rules did not run");
    return found;
  };
  return { open, evaluate, send: (method, params) => page.send(method, params), runRules };
}

/** The findings of a probe, and what failed in its page, which is never a pass. */
async function probed(name, probe) {
  try {
    return { found: await probe(), failed: null };
  } catch (error) {
    return { found: [], failed: `${name}: ${error.message}` };
  }
}

/** The self-test: each planted fault must be found, and what is kept must not. Gives back the names of those that fail. */
async function plantsFound(session) {
  const missed = [];
  const tell = (name, told, ok) => {
    console.log(`${ok ? "ok  " : "FAIL"} ${name}: ${told}`);
    if (!ok) missed.push(name);
  };
  const found = (name, { found: seen, failed }) => tell(name, failed ?? seen[0] ?? "was not found", failed === null && seen.length > 0);
  const kept = (name, { found: seen, failed }) => tell(name, failed ?? seen[0] ?? "nothing found", failed === null && seen.length === 0);
  for (const [rule, plant] of Object.entries(PLANTS)) {
    const [width, height, expected] = PLANT_SIZE[rule] ?? [1440, 900, null];
    const reference = rule === "empty" || rule === "scrolls" || rule === "gap";
    const rules = rulesFor({ expected, reference, blocks: PLANT_BLOCKS[rule] ?? null, columns: PLANT_COLUMNS[rule] ?? null });
    found(rule, await probed(rule, () => plantedRules(session, plant, [width, height], rules)));
  }
  const sideways = async () => (await plantedRules(session, SCROLLS_INSIDE, [1440, 900], RULES)).filter((one) => one.startsWith("runs out sideways"));
  kept("sideways inside its own scroll", await probed("inside", sideways));
  found("still", await probed("still", () => pageAskedOnce(session, FLICKER)));
  found("scrolling", await probed("scrolling", () => pagesAskedWhileScrolling(session, TWICE)));
  found("drag", await probed("drag", () => drag(session, true)));
  found("long", await probed("long", () => categoryListKeepsItsPlace(session, JUMP)));
  found("depot", await probed("depot", () => depotValues(session, VALUE_STAYS)));
  for (const [name, plant] of [["tips out", TIP_OUT], ["tips gone", TIP_GONE]]) found(name, await probed(name, () => tips(session, plant)));
  return missed;
}

/** The findings of `rules` on Dokumente at `size` in light, with `plant` in the page. */
async function plantedRules(session, plant, size, rules) {
  await session.open("mock&view=documents", size, "light");
  await session.evaluate(plant);
  return session.runRules(rules);
}

/** Every probe, and with `--still` none of the views at every size, their fits, filters and states. */
async function checkAll(session) {
  const probes = [["still", pageAskedOnce], ["scrolling", pagesAskedWhileScrolling], ["long", categoryListKeepsItsPlace], ["fluid", fluid], ["endless", endless], ["busy month", busyMonth], ["two pages", twoPages], ["tips", tips], ["depot", depotValues]];
  if (!process.argv.includes("--still")) {
    probes.push(["views", checkViews], ["drag", (one) => drag(one, false)], ["fits", checkFits], ["filters", checkFilters], ["Zusammenhang", checkZusammenhang], ["states", checkStates]);
  }
  const findings = [];
  for (const [name, probe] of probes) {
    const { found, failed } = await probed(name, () => probe(session));
    findings.push(...found, ...(failed === null ? [] : [failed]));
  }
  return findings;
}

async function checkViews(session) {
  const findings = [];
  for (const view of VIEWS) {
    // One line per view, so a run that stops shows where.
    console.log(`views: ${view}, ${Math.round(performance.now() / 1000)} s`);
    for (const [width, height, expected] of SIZES) {
      for (const theme of THEMES) {
        await session.open(`mock&${view}`, [width, height], theme, 700);
        const found = await session.runRules(rulesFor({ expected, ...tablesAt(view, [width, height], expected) }));
        for (const one of found) findings.push(`${view} ${width}×${height} ${theme}: ${one}`);
      }
    }
  }
  return findings;
}

/** What the tables give a view at a size: nothing but at the reference size of its step. */
function tablesAt(view, [width, height], expected) {
  const reference = REFERENCES.includes(`${width}×${height}`);
  const at = (table) => (reference ? (table[view]?.[expected] ?? null) : null);
  return { reference, blocks: at(BLOCKS), columns: at(COLUMNS), months: at(ACCOUNT_MONTHS) };
}

async function checkFits(session) {
  const findings = [];
  for (const view of FITTED) {
    for (const fit of FITS) {
      await session.open(`mock&${view}&${fit}`, [1440, 900], "light");
      for (const found of await session.runRules()) findings.push(`${view} ${fit}: ${found}`);
    }
  }
  return findings;
}

async function checkFilters(session) {
  const findings = [];
  for (const view of ["view=documents", "view=accounts&bookings=all"]) {
    for (const theme of THEMES) {
      await session.open(`mock&${view}`, [1440, 900], theme);
      await session.evaluate(`document.querySelector("[data-content] [role=combobox]")?.click()`);
      await sleep(300);
      const opened = await session.evaluate(`Boolean(document.querySelector("[role=listbox]:popover-open"))`);
      if (!opened) findings.push(`${view} ${theme}: the filter did not open its list`);
      for (const found of await session.runRules()) findings.push(`${view} ${theme} with a filter open: ${found}`);
    }
  }
  return findings;
}

async function checkZusammenhang(session) {
  const findings = [];
  for (const theme of THEMES) {
    await session.open("mock&view=documents", [1440, 900], theme);
    await session.evaluate(`[...document.querySelectorAll("${DOCUMENT_ROWS}")].find((e) => e.textContent.includes("Rechnung Beispiel Musik"))?.click()`);
    await sleep(600);
    await session.evaluate(`[...document.querySelectorAll("section[aria-label=Zusammenhang] button")].find((b) => b.textContent.trim() === "Zeigen")?.click()`);
    await sleep(600);
    const cards = await session.evaluate(`document.querySelectorAll("dialog[open] section button[title]").length`);
    if (cards !== 7) findings.push(`documents ${theme}: the picture Zusammenhang shows ${cards} cards, 7 expected`);
    const out = await session.evaluate(`(() => { const d = document.querySelector("dialog[open]"); if (!d) return "no dialog"; for (const el of d.querySelectorAll("*")) { const r = el.getBoundingClientRect(); if (r.width > 0 && r.right > d.getBoundingClientRect().right + 1) return "runs out of its dialog to " + Math.round(r.right) + " px"; } return d.scrollWidth > d.clientWidth + 1 ? "scrolls sideways" : ""; })()`);
    if (out) findings.push(`documents ${theme}, Zusammenhang: ${out}`);
    for (const found of await session.runRules()) findings.push(`documents ${theme} with Zusammenhang open: ${found}`);
  }
  return findings;
}

async function checkStates(session) {
  const findings = [];
  for (const view of LISTS) {
    for (const state of STATES) {
      await session.open(`mock=${state}&${view}`, [1440, 900], "light", state === "slow" ? 600 : 900);
      for (const found of await session.runRules()) findings.push(`${view} ${state}: ${found}`);
    }
  }
  return findings;
}

await main();
