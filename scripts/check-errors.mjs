#!/usr/bin/env node
// Every call of a command in the window reads its failure (#59). A call `commands.x(...)` passes when the lines of its
// statement read the error (`.error`, `"error"`, `!== "ok"`), when it is handed to a helper of the same file that does
// (`run(() => commands.x())`, `settle(...)`, `dataOr(await commands.x(), ...)`), or when a comment `// failure: ...`
// says on purpose what a failure leaves, such as a count that keeps its value. Text based and strict on purpose: a call
// that only reads `status === "ok"` and drops the rest fails.
//
//   node scripts/check-errors.mjs     exit 0 when every call passes
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
/** Helpers of the same file that read the failure of the call handed to them. */
const HANDLERS = ["run", "settle", "dataOr", "switchDownloads", "act"];
const MARK = /\/\/ failure: \S/;
/** How far the reading of an answer may stand from its call, in lines. */
const SCOPE = 30;

const indent = (line) => line.length - line.trimStart().length;
/** An answer reads its failure: its error, a test for it, or an `else` after the test for "ok". */
const reads = (name) =>
  new RegExp(String.raw`\b${name}\.error\b|\b${name}\.status\s*(!==\s*"ok"|===\s*"error")|\b${name}\.status\s*===\s*"ok"\)[^\n]*\n(?:[^\n]*\n){0,6}?\s*(?:\}\s*)?else\b`);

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

/** The calls of a file that do not read their failure, with their line. */
export function uncheckedCalls(text) {
  const found = [];
  const lines = text.split("\n");
  for (const match of text.matchAll(/commands\.(\w+)\(/g)) {
    const before = text.slice(Math.max(0, match.index - 80), match.index).replace(/\s+/g, " ");
    if (HANDLERS.some((handler) => new RegExp(String.raw`\b${handler}\([^()]*?(?:\(\) => )?(?:await )?$`).test(before))) continue;
    const line = text.slice(0, match.index).split("\n").length - 1;
    if (lines.slice(Math.max(0, line - 2), line + 1).some((row) => MARK.test(row))) continue;
    let names = [];
    let from = line;
    const assigned = /.*\b(?:const|let)\s+(\w+)\s*=(?!=)[^;{]*$/.exec(before);
    const then = /^[^;]*?\.then\(\s*\(?\s*(\w+)\s*\)?\s*=>/.exec(text.slice(match.index, match.index + 400));
    if (assigned) names = [assigned[1]];
    else if (then) names = [then[1]];
    else {
      // In a Promise.all whose answers are taken apart, every answer reads its failure.
      for (let up = line; up >= Math.max(0, line - 10); up -= 1) {
        const all = /(?:const|let)\s+\[([^\]]+)\]\s*=\s*await\s+Promise\.all\(/.exec(lines[up] ?? "");
        if (all) {
          names = all[1].split(",").map((name) => name.trim()).filter(Boolean);
          from = up;
          break;
        }
      }
    }
    if (from !== line && lines.slice(Math.max(0, from - 2), from + 1).some((row) => MARK.test(row))) continue;
    const block = blockOf(lines, from);
    if (names.length > 0 && names.every((name) => reads(name).test(block))) continue;
    found.push({ line: line + 1, command: match[1] });
  }
  return found;
}

function files() {
  const out = execFileSync("git", ["ls-files", "--cached", "--others", "--exclude-standard", "-z", "src"], { cwd: ROOT });
  return out
    .toString("utf8")
    .split("\0")
    .filter((file) => /\.tsx?$/.test(file) && !/\.test\.tsx?$/.test(file) && file !== "src/bindings.ts" && !file.startsWith("src/dev/") && existsSync(path.join(ROOT, file)));
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const errors = files().flatMap((file) => uncheckedCalls(readFileSync(path.join(ROOT, file), "utf8")).map((call) => `${file}:${call.line}: commands.${call.command} without reading its failure`));
  for (const error of errors) console.log(error);
  console.log(`errors: ${errors.length === 0 ? "ok" : `${errors.length} call(s) without their failure`}`);
  process.exit(errors.length === 0 ? 0 : 1);
}
