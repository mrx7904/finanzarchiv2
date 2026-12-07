#!/usr/bin/env node
// The README says what the app can do (knowledge/conventions.md, "Documentation"): its section "Stand" names the
// version of `src-tauri/tauri.conf.json` and every view of the sidebar (`VIEW_GROUPS` in `src/views.ts`, and
// "Einstellungen" at its foot), each as a word of its own.
//
//   node scripts/check-readme.mjs     exit 0 when the README keeps up
import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import { isCommand, ROOT } from "./root.mjs";

/** The file the sidebar takes its views from. */
const VIEWS_FILE = "src/views.ts";

/** The section "Stand" of the README up to the next heading of its level, null when it has none. */
export function stand(readme) {
  const start = readme.search(/^## Stand\s*$/m);
  if (start < 0) return null;
  const rest = readme.slice(start + 1);
  const end = rest.search(/^## /m);
  return end < 0 ? rest : rest.slice(0, end);
}

/** The label of every entry with an id, a label and an icon, in any order of its keys, and Einstellungen. */
export function sidebarViews(views) {
  const entries = [...views.matchAll(/\{([^{}]*)\}/g)].map((match) => match[1]);
  const labels = entries
    .filter((entry) => /\bid:\s*"[\w-]+"/.test(entry) && /\bicon:\s*"[\w-]+"/.test(entry))
    .map((entry) => /\blabel:\s*"([^"]+)"/.exec(entry)?.[1])
    .filter(Boolean);
  return [...new Set([...labels, "Einstellungen"])];
}

const escaped = (text) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

/** Whether `words` stands in `text` with no letter or digit beside it, and no further figure after a version. */
function namesWhole(text, words) {
  return new RegExp(`(?<![\\p{L}\\p{N}])${escaped(words)}(?![\\p{L}\\p{N}]|\\.\\p{N})`, "u").test(text);
}

export function readmeErrors(root) {
  const errors = [];
  const readme = readFileSync(path.join(root, "README.md"), "utf8");
  const section = stand(readme);
  if (!section) return ["README.md has no section \"## Stand\""];
  const config = JSON.parse(readFileSync(path.join(root, "src-tauri/tauri.conf.json"), "utf8"));
  if (!namesWhole(section, `Version ${config.version}`)) errors.push(`README.md: "Stand" does not name the version ${config.version} of tauri.conf.json`);
  for (const view of sidebarViews(readFileSync(path.join(root, VIEWS_FILE), "utf8"))) {
    if (!namesWhole(section, view)) errors.push(`README.md: "Stand" does not name the view "${view}" of the sidebar`);
  }
  return errors;
}

if (isCommand(import.meta)) {
  const errors = existsSync(path.join(ROOT, "README.md")) ? readmeErrors(ROOT) : ["README.md is missing"];
  for (const error of errors) console.log(error);
  console.log(`readme: ${errors.length === 0 ? "ok" : `${errors.length} error(s)`}`);
  process.exit(errors.length === 0 ? 0 : 1);
}
