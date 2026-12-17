#!/usr/bin/env node
/**
 * The one check of the repository (knowledge/conventions.md, "Check").
 *
 *   node scripts/check.mjs              exit 0 when every step passes, 1 otherwise
 *   node scripts/check.mjs --self-test  proves that each step can fail: one fault planted per step
 */
import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { isCommand, ROOT } from "./root.mjs";

function trackedFiles(root) {
  if (existsSync(path.join(root, ".git"))) {
    const out = execFileSync("git", ["ls-files", "--cached", "--others", "--exclude-standard", "-z"], { cwd: root });
    return out.toString("utf8").split("\0").filter((f) => f && existsSync(path.join(root, f)));
  }
  return walk(root, root);
}

function walk(dir, root) {
  const found = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    if ([".git", "node_modules", "target"].includes(entry.name)) continue;
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) found.push(...walk(full, root));
    else found.push(path.relative(root, full).split(path.sep).join("/"));
  }
  return found;
}

function readText(root, file) {
  const bytes = readFileSync(path.join(root, file));
  return bytes.includes(0) ? null : bytes.toString("utf8");
}

/** The text without fenced blocks and inline code, so a path in code is not a link. */
function prose(text) {
  return text.replace(/```[\s\S]*?```/g, (block) => block.replace(/[^\n]/g, " ")).replace(/`[^`\n]*`/g, "``");
}

/** The path a link names without its anchor and its line, null when an escape of it does not decode. */
function linkedPath(target) {
  try {
    return decodeURIComponent(target.split("#")[0].replace(/:\d+$/, ""));
  } catch {
    // A "%" that starts no escape, which the caller names as a broken link.
    return null;
  }
}

export function checkLinks(root, files) {
  const errors = [];
  for (const file of files.filter((f) => f.endsWith(".md"))) {
    const text = prose(readText(root, file) ?? "");
    for (const match of text.matchAll(/\]\(([^)\s]+)\)/g)) {
      const target = match[1];
      if (/^[a-z]+:/i.test(target) || target.startsWith("#")) continue;
      const clean = linkedPath(target);
      if (clean === null) errors.push(`${file}: broken link ${target}, its % does not decode`);
      else if (!existsSync(path.resolve(root, path.dirname(file), clean))) errors.push(`${file}: broken link ${target}`);
    }
  }
  return errors;
}

function readRequirements(root) {
  const file = path.join(root, "spec", "requirements.md");
  if (!existsSync(file)) return null;
  const requirements = new Map();
  let current = null;
  for (const line of readFileSync(file, "utf8").split(/\r?\n/)) {
    const heading = line.match(/^### (FA-\d+)\b/);
    if (heading) {
      current = heading[1];
      requirements.set(current, []);
      continue;
    }
    const issue = line.match(/^Issue:\s*(.+)$/);
    if (issue && current) requirements.get(current).push(...(issue[1].match(/#\d+/g) ?? []));
  }
  return requirements;
}

function readIssues(root) {
  const dir = path.join(root, "issues");
  const issues = new Map();
  if (!existsSync(dir)) return issues;
  for (const name of readdirSync(dir)) {
    const digits = name.match(/^(\d{3})-.+\.md$/);
    if (!digits) continue;
    const text = readFileSync(path.join(dir, name), "utf8");
    const line = text.match(/\*\*Requirements\*\*:\s*([^·\n]+)/);
    const ids = line ? (line[1].match(/FA-\d+/g) ?? []) : [];
    // "005" is #05, "096" is #96, "105" is #105: the leading zeros go, two figures stay.
    issues.set(`#${String(Number(digits[1])).padStart(2, "0")}`, { name, ids });
  }
  return issues;
}

function checkTraceability(root) {
  const requirements = readRequirements(root);
  if (!requirements) return [];
  const issues = readIssues(root);
  const indexFile = path.join(root, "issues", "README.md");
  const indexText = existsSync(indexFile) ? readFileSync(indexFile, "utf8") : "";
  const errors = [];
  for (const [id, named] of requirements) {
    if (named.length === 0) errors.push(`${id} names no issue`);
    for (const issue of named) {
      if (!issues.has(issue)) errors.push(`${id} names ${issue}, which has no file`);
      else if (!issues.get(issue).ids.includes(id)) errors.push(`${id} names ${issue}, which does not list ${id}`);
    }
  }
  for (const [issue, { name, ids }] of issues) {
    if (ids.length === 0) errors.push(`${issue} (${name}) lists no requirement`);
    for (const id of ids) if (!requirements.has(id)) errors.push(`${issue} lists ${id}, which is not in requirements.md`);
    if (!indexText.includes(`(${name})`)) errors.push(`${issue} (${name}) is missing in issues/README.md`);
  }
  return errors;
}

/** ISO 13616 reads "A" as 10, "B" as 11 and so on: the code of the letter less 55. */
const LETTER_OFFSET = 55;

/** Only a string with a valid check sum can be an account. The two public examples of the IBAN
 * standard (ISO 13616) are allowed, tests read them. */
function ibanIsValid(text) {
  const compact = text.replace(/\s/g, "");
  const moved = compact.slice(4) + compact.slice(0, 4);
  let rest = 0;
  for (const char of moved) {
    const digits = /[0-9]/.test(char) ? char : String(char.charCodeAt(0) - LETTER_OFFSET);
    for (const digit of digits) rest = (rest * 10 + Number(digit)) % 97;
  }
  return rest === 1;
}
const PUBLIC_EXAMPLE_IBANS = new Set([["DE89", "3704", "0044", "0532", "0130", "00"].join(""), ["GB82", "WEST", "1234", "5698", "7654", "32"].join("")]);
/** A valid IBAN for the self-test, made at run time so no file of the repository holds one. */
function probeIban() {
  const bban = "12345678" + "0000004711";
  for (let checkDigits = 2; checkDigits < 99; checkDigits++) {
    const candidate = "DE" + String(checkDigits).padStart(2, "0") + bban;
    if (ibanIsValid(candidate)) return candidate;
  }
  return "";
}

/** The corpora the generator writes, whose IBANs are invented with a valid check sum (knowledge/decision-public-repository.md). */
const GENERATED_CORPORA = ["fixtures/synthetic/", "fixtures/chat/"];

// The public senders of PayPal and Amazon are allowed (knowledge/decision-public-repository.md, "Enforcement").
const ALLOWED_MAIL = /@(users\.noreply\.github\.com|example\.(com|org|net))$|^noreply@anthropic\.com$|@([a-z0-9-]+\.)*(paypal|amazon)\.(de|com|co\.uk)$/i;
const IMAGE_NAME = /@\d+x\.(png|jpe?g|webp|gif|svg)$/i;
const PATTERNS = [
  { what: "an IBAN", regex: /\b[A-Z]{2}\d{2}(?: ?[A-Z0-9]{4}){3,7}(?: ?[A-Z0-9]{1,3})?\b/g, allowed: (file, hit) => GENERATED_CORPORA.some((corpus) => file.startsWith(corpus)) || !ibanIsValid(hit) || PUBLIC_EXAMPLE_IBANS.has(hit.replace(/\s/g, "")) },
  // An image name such as "128x128@2x.png" has the shape of an address and is none.
  { what: "a mail address", regex: /[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}/g, allowed: (_file, hit) => ALLOWED_MAIL.test(hit) || IMAGE_NAME.test(hit) },
  { what: "a path into a home folder", regex: /\b[A-Za-z]:[\\/]+Users[\\/]+[^\\/\s"'`]+|\/(?:Users|home)\/[A-Za-z0-9._-]+/g, allowed: () => false },
];

function checkPrivacy(root, files) {
  const errors = [];
  for (const file of files) {
    if (file === "scripts/check.mjs") continue;
    const text = readText(root, file);
    if (text === null) continue;
    for (const { what, regex, allowed } of PATTERNS) {
      for (const hit of text.match(regex) ?? []) {
        if (!allowed(file, hit)) errors.push(`${file}: looks like ${what}`);
      }
    }
  }
  return errors;
}

const LIB_RS = "src-tauri/src/lib.rs";
const TS_PROBE = "src/check-probe.ts";

/**
 * Each step with the fault that must make it fail. A probe is appended to a file or written as a
 * new one, and the self-test restores the tree afterwards.
 */
const CODE_STEPS = [
  {
    name: "cargo fmt", needs: "src-tauri/Cargo.toml", cwd: "src-tauri", command: "cargo", args: ["fmt", "--check"],
    probe: { file: LIB_RS, append: "\nfn   badly_formatted( ){}\n" },
  },
  {
    name: "cargo clippy", needs: "src-tauri/Cargo.toml", cwd: "src-tauri", command: "cargo", args: ["clippy", "--all-targets", "--", "-D", "warnings"],
    probe: { file: LIB_RS, append: "\npub fn check_probe() -> u8 {\n    let value: Option<u8> = None;\n    value.unwrap()\n}\n" },
  },
  {
    name: "cargo test", needs: "src-tauri/Cargo.toml", cwd: "src-tauri", command: "cargo", args: ["test"], pdfium: true,
    probe: { file: LIB_RS, append: "\n#[cfg(test)]\nmod check_probe {\n    #[test]\n    fn fails() {\n        assert_eq!(1 + 1, 3);\n    }\n}\n" },
  },
  {
    name: "typecheck", needs: "package.json", cwd: ".", command: "npm", args: ["run", "typecheck"],
    probe: { file: TS_PROBE, write: 'export const probe: number = "text";\n' },
  },
  {
    name: "lint", needs: "package.json", cwd: ".", command: "npm", args: ["run", "lint"],
    probe: { file: TS_PROBE, write: "export function probe(): void {\n  debugger;\n}\n" },
  },
  {
    name: "errors", needs: "scripts/check-errors.mjs", cwd: ".", command: "node", args: ["scripts/check-errors.mjs"],
    probe: { file: TS_PROBE, write: 'import { commands } from "./bindings";\n\nexport async function probe(): Promise<number> {\n  const result = await commands.listChats();\n  return result.status === "ok" ? result.data.length : 0;\n}\n' },
  },
  {
    name: "readme", needs: "scripts/check-readme.mjs", cwd: ".", command: "node", args: ["scripts/check-readme.mjs"],
    probe: { file: "src/views.ts", append: '\nexport const probeView = { id: "probe", label: "Probeansicht", icon: "check" };\n' },
  },
  {
    name: "thresholds", needs: "scripts/check-thresholds.mjs", cwd: ".", command: "node", args: ["scripts/check-thresholds.mjs"],
    probe: { file: TS_PROBE, write: "export function probe(a: number, b: number, c: number, d: number, e: number): number {\n  return a + b + c + d + e;\n}\n" },
  },
  {
    name: "test", needs: "package.json", cwd: ".", command: "npm", args: ["test"],
    probe: { file: "src/check-probe.test.ts", write: 'import { expect, it } from "vitest";\n\nit("fails", () => {\n  expect(1 + 1).toBe(3);\n});\n' },
  },
];

/** `stdio` is "inherit" for the check, which shows what a step prints, and "ignore" for the self-test. */
function runStep(root, step, stdio) {
  const result = spawnSync(step.command, step.args, {
    cwd: path.join(root, step.cwd),
    stdio,
    shell: process.platform === "win32",
  });
  return result.status === 0 ? [] : [`${step.name} failed`];
}

function presentSteps(root) {
  return CODE_STEPS.filter((step) => existsSync(path.join(root, step.needs)));
}

function fetchPdfium(root) {
  return spawnSync("node", [path.join("scripts", "fetch-pdfium.mjs")], { cwd: root, stdio: "inherit" }).status === 0;
}

/**
 * The steps that can run and why the others cannot: the tests of the core read PDFs through PDFium, which `fetch`
 * fetches when it is missing and answers whether it is there.
 */
export function withPdfium(root, steps, fetch = fetchPdfium) {
  const needing = steps.filter((step) => step.pdfium);
  if (needing.length === 0 || !existsSync(path.join(root, "scripts", "fetch-pdfium.mjs")) || fetch(root)) return { steps, errors: [] };
  return { steps: steps.filter((step) => !step.pdfium), errors: needing.map((step) => `${step.name} did not run: PDFium could not be fetched`) };
}

/** Runs one step with its probe in place and gives the tree back as it was. */
function failsWithProbe(root, step) {
  const file = path.join(root, step.probe.file);
  const before = existsSync(file) ? readFileSync(file) : null;
  try {
    writeFileSync(file, step.probe.append ? Buffer.concat([before ?? Buffer.alloc(0), Buffer.from(step.probe.append)]) : step.probe.write);
    return runStep(root, step, "ignore").length > 0;
  } finally {
    if (before === null) rmSync(file, { force: true });
    else writeFileSync(file, before);
  }
}

function check(root) {
  const files = trackedFiles(root);
  const steps = [
    ["links", checkLinks(root, files)],
    ["traceability", checkTraceability(root)],
    ["privacy", checkPrivacy(root, files)],
  ];
  const pdfium = withPdfium(root, presentSteps(root));
  steps.push(["pdfium", pdfium.errors]);
  for (const step of pdfium.steps) steps.push([step.name, runStep(root, step, "inherit")]);
  let failed = 0;
  for (const [name, errors] of steps) {
    console.log(`${name}: ${errors.length === 0 ? "ok" : `${errors.length} error(s)`}`);
    for (const error of errors) console.log(`  ${error}`);
    failed += errors.length;
  }
  console.log(`${files.length} files checked, ${failed} error(s)`);
  return failed;
}

function selfTest() {
  const dir = mkdtempSync(path.join(tmpdir(), "fa2-check-"));
  const write = (file, text) => {
    mkdirSync(path.dirname(path.join(dir, file)), { recursive: true });
    writeFileSync(path.join(dir, file), text);
  };
  const results = [];
  const passes = (name, errors) => results.push([name, errors.length === 0]);
  const fails = (name, errors) => results.push([name, errors.length > 0]);
  try {
    write("spec/requirements.md", "### FA-01 One\n\nIssue: #01\n");
    write("issues/001-one.md", "# #01 One\n\n**Requirements**: FA-01 · **Depends on**: none\n");
    write("issues/README.md", "| [#01](001-one.md) | One |\n");
    write("README.md", "[ok](spec/requirements.md)\n");
    write("fixtures/synthetic/statement.csv", probeIban() + "\n");
    write("fixtures/chat/statement.csv", probeIban() + "\n");
    let files = walk(dir, dir);
    passes("links pass on a clean tree", checkLinks(dir, files));
    passes("traceability passes on a clean tree", checkTraceability(dir));
    passes("privacy passes on a clean tree", checkPrivacy(dir, files));

    write("docs/broken.md", "[gone](nothing-here.md)\n");
    write("issues/002-two.md", "# #02 Two\n\n**Requirements**: FA-09 · **Depends on**: none\n");
    write("notes.txt", probeIban() + " " + ["owner", "mailbox.de"].join("@") + " " + ["C:", "Users", "someone", "file"].join("\\") + "\n");
    files = walk(dir, dir);
    fails("links fail on a broken link", checkLinks(dir, files));
    fails("traceability fails on an unknown requirement", checkTraceability(dir));
    const privacy = checkPrivacy(dir, files);
    fails("privacy fails on an IBAN", privacy.filter((e) => e.includes("IBAN")));
    fails("privacy fails on a mail address", privacy.filter((e) => e.includes("mail")));
    fails("privacy fails on a home path", privacy.filter((e) => e.includes("home")));
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
  // A step that fails on the clean tree would fail on its probe too and prove nothing, so both are asked.
  const pdfium = withPdfium(ROOT, presentSteps(ROOT));
  results.push(["PDFium is there for the steps that need it", pdfium.errors.length === 0]);
  for (const step of pdfium.steps) {
    results.push([`${step.name} passes on the clean tree`, runStep(ROOT, step, "ignore").length === 0]);
    results.push([`${step.name} fails on its probe`, failsWithProbe(ROOT, step)]);
  }
  for (const [name, ok] of results) console.log(`${ok ? "ok  " : "FAIL"} ${name}`);
  const failed = results.filter(([, ok]) => !ok).length;
  console.log(`${results.length} self-tests, ${failed} failed`);
  return failed;
}

if (isCommand(import.meta)) process.exit((process.argv.includes("--self-test") ? selfTest() : check(ROOT)) === 0 ? 0 : 1);
