#!/usr/bin/env node
// Every call of a command in the window reads its failure. A call `commands.x(...)` passes when the lines of its
// statement read the error (`.error`, `"error"`, `!== "ok"`), when it is handed to a helper of the same file that does
// (`run(() => commands.x())`, `settle(...)`, `dataOr(await commands.x(), ...)`), or when a comment `// failure: ...`
// says on purpose what a failure leaves, such as a count that keeps its value. Text based and strict on purpose: a call
// that only reads `status === "ok"` and drops the rest fails.
//
//   node scripts/check-errors.mjs     exit 0 when every call passes
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import { isCommand, ROOT } from "./root.mjs";

/** Helpers of the same file that read the failure of the call handed to them. */
const HANDLERS = ["run", "settle", "dataOr", "switchDownloads", "act"];
const MARK = /\/\/ failure: \S/;
/** How far the reading of an answer may stand from its call, in lines. */
const SCOPE = 30;
/** The characters after a call that are searched for its `.then`. */
const AFTER_CHARACTERS = 400;
/** The lines above a call that are searched for the `Promise.all` it stands in. */
const PROMISE_ALL_LINES = 10;
/** The lines above a call or its `Promise.all` that may hold its `// failure:`. */
const MARK_LINES = 2;

const indent = (line) => line.length - line.trimStart().length;
/** The pattern of an answer that reads its failure: its error, a test for it, or an `else` after the test for "ok". */
const readingOf = (name) =>
  new RegExp(String.raw`\b${name}\.error\b|\b${name}\.status\s*(!==\s*"ok"|===\s*"error")|\b${name}\.status\s*===\s*"ok"\)[^\n]*\n(?:[^\n]*\n){0,6}?\s*(?:\}\s*)?else\b`);

/** The calls of a file that do not read their failure, with their line. */
export function uncheckedCalls(text) {
  const found = [];
  const lines = text.split("\n");
  for (const match of text.matchAll(/commands\.(\w+)\(/g)) {
    const before = statementBefore(text, match.index);
    if (handedToHelper(before.replace(/\s+/g, " "))) continue;
    const line = text.slice(0, match.index).split("\n").length - 1;
    if (marked(lines, line)) continue;
    const after = text.slice(match.index, match.index + AFTER_CHARACTERS);
    const { names, from } = answersOf(lines, before, after, line);
    if (from !== line && marked(lines, from)) continue;
    const block = blockOf(lines, from);
    if (names.length > 0 && names.every((name) => readingOf(name).test(block))) continue;
    found.push({ line: line + 1, command: match[1] });
  }
  return found;
}

/** The text of the statement a call stands in, up to the call: back to the `;` or the brace before it. */
function statementBefore(text, at) {
  const start = Math.max(text.lastIndexOf(";", at - 1), text.lastIndexOf("{", at - 1), text.lastIndexOf("}", at - 1));
  return text.slice(start + 1, at);
}

function handedToHelper(before) {
  return HANDLERS.some((handler) => new RegExp(String.raw`\b${handler}\([^()]*?(?:\(\) => )?(?:await )?$`).test(before));
}

function marked(lines, line) {
  return lines.slice(Math.max(0, line - MARK_LINES), line + 1).some((row) => MARK.test(row));
}

/** The names the answer of the call on `line` is kept under, and the line its statement begins on. */
function answersOf(lines, before, after, line) {
  const assigned = /\b(?:const|let)\s+(\w+)\s*=(?!=)[^;{]*$/.exec(before);
  if (assigned) return { names: [assigned[1]], from: line - before.slice(assigned.index).split("\n").length + 1 };
  const then = /^[^;]*?\.then\(\s*\(?\s*(\w+)\s*\)?\s*=>/.exec(after);
  if (then) return { names: [then[1]], from: line };
  // In a Promise.all whose answers are taken apart, every answer reads its failure.
  for (let up = line; up >= Math.max(0, line - PROMISE_ALL_LINES); up -= 1) {
    const all = /(?:const|let)\s+\[([^\]]+)\]\s*=\s*await\s+Promise\.all\(/.exec(lines[up] ?? "");
    if (all) return { names: all[1].split(",").map((name) => name.trim()).filter(Boolean), from: up };
  }
  return { names: [], from: line };
}

/** The lines from `from` until its block ends, at most SCOPE. */
function blockOf(lines, from) {
  const own = indent(lines[from] ?? "");
  const out = [];
  for (let line = from; line < Math.min(lines.length, from + SCOPE); line += 1) {
    const text = lines[line] ?? "";
    if (line > from && text.trim() !== "" && indent(text) < own) break;
    out.push(text);
  }
  return out.join("\n");
}

function files() {
  const out = execFileSync("git", ["ls-files", "--cached", "--others", "--exclude-standard", "-z", "src"], { cwd: ROOT });
  return out
    .toString("utf8")
    .split("\0")
    .filter((file) => /\.tsx?$/.test(file) && !/\.test\.tsx?$/.test(file) && file !== "src/bindings.ts" && !file.startsWith("src/dev/") && existsSync(path.join(ROOT, file)));
}

if (isCommand(import.meta)) {
  const errors = files().flatMap((file) => uncheckedCalls(readFileSync(path.join(ROOT, file), "utf8")).map((call) => `${file}:${call.line}: commands.${call.command} without reading its failure`));
  for (const error of errors) console.log(error);
  console.log(`errors: ${errors.length === 0 ? "ok" : `${errors.length} call(s) without their failure`}`);
  process.exit(errors.length === 0 ? 0 : 1);
}
