#!/usr/bin/env node
/**
 * Counts what knowledge/decision-clean-code.md measures.
 *
 *   node scripts/count-code.mjs <path>...             the lines, the comment lines and what is over a threshold
 *   node scripts/count-code.mjs <path> --sample 20    also 20 comments drawn by chance, the same ones for one --seed
 *   node scripts/count-code.mjs <path> --distribution also how the lengths, arguments and depths are spread
 *   node scripts/count-code.mjs --sections            the table of the sections, one row per issue of `SECTIONS`
 *
 * It reads the text and builds nothing. A comment is told from a string by walking the file, so "//" inside a
 * string is no comment. A function is found by its head and its braces, which is exact for code the formatters
 * and the compilers accept, and close for JSX: an apostrophe in the text of an element is read as the start of a
 * string up to the end of its line, and "//" there as a comment unless a colon stands before it. A file whose braces do not close is named instead of counted wrong.
 */
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import path from "node:path";
import { CLOSING, closingOf, depthOf, functionsOf, OPENING } from "./code-functions.mjs";
import { CODE, COMMENT, endOfLine, kindsOf } from "./code-kinds.mjs";
import { isCommand, ROOT } from "./root.mjs";

/** The numbers of knowledge/decision-clean-code.md, "Thresholds". The test holds the two together. */
export const THRESHOLDS = {
  code: { lines: 60, arguments: 4, depth: 3, file: 600 },
  tests: { lines: 100, arguments: 5, depth: 3, file: 1000 },
};

const INTAKE = ["archive", "documents", "intake", "folders", "downloads", "mail", "orders"];
const ACCOUNTS = ["statements", "accounts", "account_months", "balances", "moves", "hand"];
const BUILD_FILES = ["src-tauri/Cargo.toml", "src-tauri/clippy.toml", "vite.config.ts", "index.html"];

/** What each issue covers, as its section "The section" says. `shallow` takes the files of a folder, not its folders. */
export const SECTIONS = {
  174: modules("readers", "kinds", "dates", "naming", "pages", "pdf", "previews", "ollama", "measured", "fixed"),
  175: modules(...INTAKE, "log", "background", "tray", "menu", "lib", "main", "testing", "catch_up"),
  176: modules("checks", "review", "corrections", "links", "payments", "paid_by", "paid_outside", "invoices", "joined"),
  177: modules(...ACCOUNTS, "depot", "money", "days", "parties", "categorize"),
  178: modules("evaluations", "recurring", "salary", "hints", "taxes", "chat", "search", "export"),
  179: ["src-tauri/src/commands"],
  180: ["src/ui", "src/showcase", "src/dev", "src/intake", { shallow: "src" }],
  181: ["src/documents", "src/review", "src/joined", "src/export"],
  182: ["src/money", "src/evaluations", "src/start"],
  183: ["src/taxes", "src/chat", "src/settings"],
  184: ["scripts", "src-tauri/examples", "src-tauri/build.rs", ...BUILD_FILES],
};

/** Every path the rules hold for (knowledge/decision-clean-code.md, its head): the whole code. */
export const CODE_PATHS = ["src-tauri/src", "src-tauri/examples", "src-tauri/build.rs", "src", "scripts", ...BUILD_FILES];

function modules(...names) {
  return names.flatMap((name) => [`src-tauri/src/${name}.rs`, `src-tauri/src/${name}`]);
}

const LANGUAGES = { rs: "rust", ts: "script", tsx: "script", mjs: "script", js: "script", css: "css", toml: "toml", html: "html" };
/** Generated, or never edited after it was committed: no section reads them. */
const NEVER_READ = ["src/bindings.ts", "src-tauri/gen/", "src-tauri/migrations/"];
const NEVER_WALKED = [".git", "node_modules", "target", "dist"];

/** Each line with what stands on it: `first` is the kind of its first character that is no space, -1 on an empty line. */
function linesOf(text, kinds) {
  const lines = [];
  let start = 0;
  while (start < text.length) {
    const end = endOfLine(text, start);
    let first = -1;
    let comment = false;
    for (let i = start; i < end; i += 1) {
      if (/\s/.test(text[i])) continue;
      if (first === -1) first = kinds[i];
      if (kinds[i] === COMMENT) comment = true;
    }
    // An empty line inside a block comment: the comment goes on over its line break.
    const inComment = first === -1 && kinds[end] === COMMENT;
    lines.push({ start, end, first, comment, inComment });
    start = end + 1;
  }
  return lines;
}

const DOC = /^\s*(\/\/\/|\/\/!|\/\*\*|\/\*!)/;

/** The comments of a file: lines of comment that follow each other are one, a comment beside code is one of its own. */
function commentsOf(text, lines) {
  const comments = [];
  let open = null;
  lines.forEach((line, index) => {
    const words = text.slice(line.start, line.end);
    if (line.inComment && open) {
      open.lines += 1;
    } else if (line.first !== COMMENT) {
      open = null;
      if (line.comment) comments.push({ line: index + 1, lines: 1, text: words.trim(), doc: false, beside: true });
    } else if (open) {
      open.lines += 1;
    } else {
      open = { line: index + 1, lines: 1, text: words.trim(), doc: DOC.test(words), beside: false };
      comments.push(open);
    }
  });
  return comments;
}

/** The head of a module under `#[cfg(test)]` up to its name, without what follows the name. */
const TEST_MODULE = String.raw`#\[cfg\(test\)\]\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+`;

/** The bodies of the modules under `#[cfg(test)]` of a Rust file. */
function testRanges(code) {
  const ranges = [];
  for (const match of code.matchAll(new RegExp(String.raw`${TEST_MODULE}\w+\s*\{`, "g"))) {
    const open = match.index + match[0].length - 1;
    ranges.push([open, closingOf(code, open)]);
  }
  return ranges;
}

const declaredAsTests = new Map();

/** Whether a Rust file is a module a parent declares under `#[cfg(test)]`, itself or one of the folders it lies in. */
function isTestModule(file) {
  if (declaredAsTests.has(file)) return declaredAsTests.get(file);
  const folder = path.dirname(file);
  const base = path.basename(file, ".rs");
  const name = base === "mod" ? path.basename(folder) : base;
  const home = base === "mod" ? path.dirname(folder) : folder;
  const parents = [path.join(home, "mod.rs"), path.join(home, "lib.rs"), path.join(home, "main.rs"), `${home}.rs`];
  const parent = parents.find((one) => one !== file && existsSync(one));
  let answer = false;
  declaredAsTests.set(file, answer);
  if (parent && base !== "lib" && base !== "main") {
    const text = readFileSync(parent, "utf8");
    const declared = new RegExp(String.raw`${TEST_MODULE}${name}\s*;`).test(text);
    answer = declared || isTestModule(parent);
  }
  declaredAsTests.set(file, answer);
  return answer;
}

function isTestFile(file, language) {
  if (language === "rust") return isTestModule(path.resolve(file));
  return /\.test\.[a-z]+$/.test(file);
}

function blanked(text, kinds) {
  let code = "";
  for (let i = 0; i < text.length; i += 1) code += kinds[i] === CODE || text[i] === "\n" ? text[i] : " ";
  return code;
}

function lineAt(lines, place) {
  let low = 0;
  let high = lines.length - 1;
  while (low < high) {
    const middle = (low + high + 1) >> 1;
    if (lines[middle].start <= place) low = middle;
    else high = middle - 1;
  }
  return low;
}

function balanced(code) {
  const openers = [];
  for (const char of code) {
    if (OPENING[char]) openers.push(char);
    else if (CLOSING[char] && openers.pop() !== CLOSING[char]) return false;
  }
  return openers.length === 0;
}

/** `name` is how the file is printed. */
export function countFile(file, name = file) {
  const language = LANGUAGES[path.extname(file).slice(1)];
  const text = readFileSync(file, "utf8");
  const kinds = kindsOf(text, language);
  const lines = linesOf(text, kinds);
  const code = blanked(text, kinds);
  const wholeTest = isTestFile(file, language);
  const ranges = language === "rust" && !wholeTest ? testRanges(code) : [];
  const inTests = (place) => wholeTest || ranges.some(([from, to]) => place > from && place < to);
  const found = functionsOf(code, language, file);
  const bodies = new Set(found.map((one) => one.body));
  const functions = found.map((one) => {
    const first = lineAt(lines, one.start);
    const last = lineAt(lines, one.end);
    const written = lines.slice(first, last + 1).filter((line) => line.first !== -1 && line.first !== COMMENT).length;
    const depth = code[one.body] === "{" ? depthOf(code, { open: one.body, close: one.end }, language, bodies) : 0;
    const test = one.test || inTests(one.start);
    return { file: name, line: first + 1, name: one.name, lines: written, arguments: one.arguments, depth, test };
  });
  const testLines = wholeTest
    ? lines.length
    : ranges.reduce((sum, [from, to]) => sum + lineAt(lines, to) - lineAt(lines, from) + 1, 0);
  return {
    file: name,
    language,
    lines: lines.length,
    testLines,
    wholeTest,
    comments: commentsOf(text, lines).map((one) => ({ ...one, file: name })),
    functions: functions.sort((a, b) => a.line - b.line),
    balanced: language === "html" || balanced(code),
  };
}

function walk(folder) {
  const found = [];
  for (const entry of entriesOf(folder)) {
    const full = path.join(folder, entry.name);
    if (entry.isDirectory()) {
      if (!NEVER_WALKED.includes(entry.name)) found.push(...walk(full));
    } else if (LANGUAGES[path.extname(entry.name).slice(1)]) found.push(full);
  }
  return found;
}

/** The files of a folder that are counted, without its folders. */
function filesIn(folder) {
  return entriesOf(folder)
    .filter((entry) => !entry.isDirectory() && LANGUAGES[path.extname(entry.name).slice(1)])
    .map((entry) => path.join(folder, entry.name));
}

function entriesOf(folder) {
  return readdirSync(folder, { withFileTypes: true }).sort((a, b) => (a.name < b.name ? -1 : 1));
}

/** The given paths that do not exist, each named rather than counted as nothing. */
export function missingOf(paths, root = process.cwd()) {
  return paths.filter((given) => !existsSync(path.resolve(root, given)));
}

/** The files under the given paths that are counted, each once and in the same order every time. */
export function filesOf(paths, root = process.cwd()) {
  const found = new Set();
  for (const given of paths) {
    const full = path.resolve(root, typeof given === "string" ? given : given.shallow);
    if (!existsSync(full)) continue;
    const deep = typeof given === "string";
    const files = !statSync(full).isDirectory() ? [full] : deep ? walk(full) : filesIn(full);
    for (const file of files) {
      const name = path.relative(root, file).split(path.sep).join("/");
      if (!NEVER_READ.some((never) => name === never || name.startsWith(never))) found.add(name);
    }
  }
  return [...found].sort();
}

const MEASURES = ["lines", "arguments", "depth"];

function over(counted) {
  const found = [];
  for (const file of counted) {
    for (const one of file.functions) {
      const limits = THRESHOLDS[one.test ? "tests" : "code"];
      const measures = MEASURES.filter((measure) => one[measure] > limits[measure]);
      if (measures.length > 0) found.push({ ...one, measures });
    }
  }
  return found;
}

function longFiles(counted) {
  return counted.filter((file) => file.lines > THRESHOLDS[file.wholeTest ? "tests" : "code"].file);
}

/**
 * Everything over a threshold, one finding per measure: `name` is null for a file, whose `measure` is "lines"
 * and whose `line` is 1.
 */
export function findingsOf(counted) {
  const functions = over(counted).flatMap((one) =>
    one.measures.map((measure) => ({ file: one.file, line: one.line, name: one.name, test: one.test, measure, value: one[measure] })),
  );
  const files = longFiles(counted).map((file) => ({ file: file.file, line: 1, name: null, test: file.wholeTest, measure: "lines", value: file.lines }));
  return [...functions, ...files];
}

/** The sums of what was counted, the numbers the baseline of the decision holds. */
export function summarize(counted) {
  const comments = counted.flatMap((file) => file.comments);
  const whole = comments.filter((one) => !one.beside);
  const functions = counted.flatMap((file) => file.functions);
  const high = over(counted);
  const sum = (list, value) => list.reduce((total, one) => total + value(one), 0);
  return {
    files: counted.length,
    lines: sum(counted, (file) => file.lines),
    testLines: sum(counted, (file) => file.testLines),
    commentLines: sum(whole, (one) => one.lines),
    docLines: sum(whole.filter((one) => one.doc), (one) => one.lines),
    comments: comments.length,
    functions: functions.length,
    testFunctions: functions.filter((one) => one.test).length,
    over: Object.fromEntries(MEASURES.map((measure) => [measure, high.filter((one) => one.measures.includes(measure)).length])),
    overAny: high.length,
    longFiles: longFiles(counted).length,
  };
}

/** A generator of chance that gives the same numbers for the same seed (mulberry32). */
function chance(seed) {
  let state = seed >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let mixed = Math.imul(state ^ (state >>> 15), state | 1);
    mixed ^= mixed + Math.imul(mixed ^ (mixed >>> 7), mixed | 61);
    return ((mixed ^ (mixed >>> 14)) >>> 0) / 4294967296;
  };
}

/** `size` comments drawn by chance, in the order of the files. The same seed draws the same comments. */
export function sample(counted, size, seed = 1) {
  const all = counted.flatMap((file) => file.comments);
  const next = chance(seed);
  for (let i = all.length - 1; i > 0; i -= 1) {
    const other = Math.floor(next() * (i + 1));
    [all[i], all[other]] = [all[other], all[i]];
  }
  return all.slice(0, size).sort((a, b) => (a.file === b.file ? a.line - b.line : a.file < b.file ? -1 : 1));
}

/** A number with a space between its thousands, as the decisions write it. */
const spaced = (value) => String(value).replace(/\B(?=(\d{3})+$)/g, " ");

function report(counted) {
  const sums = summarize(counted);
  const { code: codeLimits, tests: testLimits } = THRESHOLDS;
  const out = [
    `files           ${spaced(sums.files)}`,
    `lines           ${spaced(sums.lines)}  (in tests ${spaced(sums.testLines)})`,
    `comment lines   ${spaced(sums.commentLines)}  (doc comments ${spaced(sums.docLines)})`,
    `comments        ${spaced(sums.comments)}`,
    `functions       ${spaced(sums.functions)}  (in tests ${spaced(sums.testFunctions)})`,
    "",
    `over a threshold: code ${codeLimits.lines} lines, ${codeLimits.arguments} arguments, depth ${codeLimits.depth}, a file ${codeLimits.file} lines,`,
    `                  tests ${testLimits.lines} lines, ${testLimits.arguments} arguments, depth ${testLimits.depth}, a file ${testLimits.file} lines`,
    `functions       ${spaced(sums.overAny)}  (lines ${sums.over.lines}, arguments ${sums.over.arguments}, depth ${sums.over.depth})`,
    `files           ${spaced(sums.longFiles)}`,
  ];
  for (const one of over(counted)) {
    const what = one.measures.map((measure) => `${measure} ${one[measure]}`).join(", ");
    out.push(`  ${one.file}:${one.line}  ${one.name}${one.test ? " (test)" : ""}: ${what}`);
  }
  for (const file of longFiles(counted)) out.push(`  ${file.file}: ${spaced(file.lines)} lines`);
  for (const file of counted.filter((one) => !one.balanced)) out.push(`  ${file.file}: its braces do not close, its functions are not counted right`);
  return out;
}

/** How much of a comment drawn by chance is printed. */
const SAMPLE_CHARACTERS = 160;

function sampleLines(counted, size, seed) {
  const out = ["", `${size} comments by chance (seed ${seed}):`];
  for (const one of sample(counted, size, seed)) {
    const more = one.lines > 1 ? ` (+${one.lines - 1} lines)` : "";
    out.push(`  ${one.file}:${one.line}  ${one.text.slice(0, SAMPLE_CHARACTERS)}${more}`);
  }
  return out;
}

function spread(values) {
  const sorted = values.toSorted((a, b) => a - b);
  const at = (share) => sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * share))] ?? 0;
  return `n ${sorted.length}, half ${at(0.5)}, 90 % ${at(0.9)}, 95 % ${at(0.95)}, 99 % ${at(0.99)}, most ${sorted.at(-1) ?? 0}`;
}

function distribution(counted) {
  const out = [""];
  for (const language of ["rust", "script"]) {
    const files = counted.filter((file) => file.language === language);
    for (const test of [false, true]) {
      const functions = files.flatMap((file) => file.functions).filter((one) => one.test === test);
      const group = `${language}, ${test ? "tests" : "code"}`;
      for (const measure of MEASURES) out.push(`${group}, ${measure} of a function: ${spread(functions.map((one) => one[measure]))}`);
      out.push(`${group}, lines of a file: ${spread(files.filter((file) => file.wholeTest === test).map((file) => file.lines))}`);
    }
  }
  return out;
}

function sectionRow(label, names, root) {
  const sums = summarize(names.map((name) => countFile(path.join(root, name), name)));
  const cells = [sums.files, sums.lines, sums.testLines, sums.commentLines, sums.docLines, sums.functions];
  return `| ${label} | ${[...cells, sums.over.lines, sums.over.arguments, sums.over.depth, sums.longFiles].map(spaced).join(" | ")} |`;
}

/** One row per section, a row of the files no section covers when there are any, and the whole code. */
function sectionTable(root) {
  const out = [
    "| Issue | Files | Lines | In tests | Comment lines | Doc comments | Functions | Over: lines | Over: arguments | Over: depth | Files over |",
    "|---|---|---|---|---|---|---|---|---|---|---|",
  ];
  const covered = new Set();
  for (const [issue, paths] of Object.entries(SECTIONS)) {
    const names = filesOf(paths, root);
    for (const name of names) covered.add(name);
    out.push(sectionRow(`#${issue}`, names, root));
  }
  const whole = filesOf(CODE_PATHS, root);
  const uncovered = whole.filter((name) => !covered.has(name));
  if (uncovered.length > 0) out.push(sectionRow("no section", uncovered, root));
  out.push(sectionRow("whole", whole, root));
  return out;
}

function valueOf(args, flag, fallback) {
  const at = args.indexOf(flag);
  return at === -1 ? fallback : Number(args[at + 1]);
}

function main(args) {
  if (args.includes("--sections")) return sectionTable(ROOT);
  const flags = ["--sample", "--seed"];
  const paths = args.filter((arg, index) => !arg.startsWith("--") && !flags.includes(args[index - 1]));
  if (paths.length === 0) return ["usage: node scripts/count-code.mjs <path>... [--sample n] [--seed n] [--distribution] | --sections"];
  const missing = missingOf(paths);
  if (missing.length > 0) {
    process.exitCode = 1;
    return missing.map((given) => `${given}: no such file or folder`);
  }
  const counted = filesOf(paths).map((name) => countFile(name));
  const size = valueOf(args, "--sample", 0);
  return [
    ...report(counted),
    ...(size > 0 ? sampleLines(counted, size, valueOf(args, "--seed", 1)) : []),
    ...(args.includes("--distribution") ? distribution(counted) : []),
  ];
}

if (isCommand(import.meta)) {
  process.stdout.write(`${main(process.argv.slice(2)).join("\n")}\n`);
}
