#!/usr/bin/env node
/**
 * Refuses what is over a threshold of knowledge/decision-clean-code.md unless its list "What stays over a
 * threshold" keeps it, and a row of that list that keeps nothing any more (knowledge/conventions.md, "Check").
 *
 *   node scripts/check-thresholds.mjs    exit 0 when everything over a threshold is kept, 1 otherwise
 *
 * A row keeps a function by its file and its name, never by its line, so a change above it moves nothing. The
 * count of a row is the most it may have: a function kept with 7 arguments that takes 8 is refused.
 */
import { readFileSync } from "node:fs";
import path from "node:path";
import { CODE_PATHS, countFile, filesOf, findingsOf, THRESHOLDS } from "./count-code.mjs";
import { isCommand, ROOT } from "./root.mjs";

export const DECISION = "knowledge/decision-clean-code.md";
const LIST_HEADING = "## What stays over a threshold";
/** The word in the column "Function" of a row that keeps a whole file. */
const THE_FILE = "the file";
/** | `file` | `name` or the file | measure | count | reason | */
const ROW = /^\|\s*`([^`]+)`\s*\|\s*(?:`([^`]+)`|the file)\s*\|\s*(lines|arguments|depth)\s*\|\s*([\d ]+)\s*\|/;

/** The rows of the list in the text of the decision. A row of a file has `name` null. */
export function keptOf(text) {
  const start = text.indexOf(`\n${LIST_HEADING}\n`);
  if (start === -1) return [];
  const rest = text.slice(start + LIST_HEADING.length + 2);
  const end = rest.search(/^## /m);
  const kept = [];
  for (const line of (end === -1 ? rest : rest.slice(0, end)).split("\n")) {
    const row = line.match(ROW);
    if (row) kept.push({ file: row[1], name: row[2] ?? null, measure: row[3], most: Number(row[4].replace(/ /g, "")) });
  }
  return kept;
}

const sameItem = (finding, row) => finding.file === row.file && finding.name === row.name && finding.measure === row.measure;

/** The findings no row keeps, and the rows that keep no finding. Each row keeps one finding. */
export function unkept(findings, kept) {
  const unused = [...kept];
  const refused = [];
  for (const finding of findings) {
    const at = unused.findIndex((row) => sameItem(finding, row) && finding.value <= row.most);
    if (at === -1) refused.push(finding);
    else unused.splice(at, 1);
  }
  return { refused, stale: unused };
}

function limitOf(finding) {
  const limits = THRESHOLDS[finding.test ? "tests" : "code"];
  return finding.name === null ? limits.file : limits[finding.measure];
}

const itemOf = (one) => (one.name === null ? THE_FILE : one.name);

export function errorsOf(findings, kept) {
  const { refused, stale } = unkept(findings, kept);
  return [
    ...refused.map((one) => `${one.file}:${one.line}  ${itemOf(one)}: ${one.measure} ${one.value}, over ${limitOf(one)} and not kept in ${DECISION}`),
    ...stale.map((row) => `${row.file}  ${itemOf(row)}: its row in ${DECISION} keeps ${row.measure} ${row.most}, and nothing of that name is over its threshold by at most that`),
  ];
}

if (isCommand(import.meta)) {
  const counted = filesOf(CODE_PATHS, ROOT).map((name) => countFile(path.join(ROOT, name), name));
  const errors = errorsOf(findingsOf(counted), keptOf(readFileSync(path.join(ROOT, DECISION), "utf8")));
  for (const error of errors) console.log(error);
  console.log(`${counted.length} files counted, ${errors.length} error(s)`);
  process.exit(errors.length === 0 ? 0 : 1);
}
