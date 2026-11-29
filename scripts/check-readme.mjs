#!/usr/bin/env node
// The README says what the app can do (#81): its section "Stand" names the version of `src-tauri/tauri.conf.json` and
// every view of the sidebar (`groups` in `src/App.tsx`, and "Einstellungen" at its foot). A lesson of 1.0, where the
// owner found the documentation "komplett veraltet".
//
//   node scripts/check-readme.mjs     exit 0 when the README keeps up
import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

/** The section "Stand" of the README, up to the next heading of its level. */
export function stand(readme) {
  const start = readme.search(/^## Stand\s*$/m);
  if (start < 0) return "";
  const rest = readme.slice(start + 1);
  const end = rest.search(/^## /m);
  return end < 0 ? rest : rest.slice(0, end);
}

/** The labels of the views of the sidebar: every entry with an id, a label and an icon in `App.tsx`, and Einstellungen. */
export function sidebarViews(app) {
  const labels = [...app.matchAll(/\{\s*id:\s*"[\w-]+",\s*label:\s*"([^"]+)",\s*icon:\s*"[\w-]+"\s*\}/g)].map((match) => match[1]);
  return [...new Set([...labels, "Einstellungen"])];
}

export function readmeErrors(root) {
  const errors = [];
  const readme = readFileSync(path.join(root, "README.md"), "utf8");
  const section = stand(readme);
  if (!section) return ["README.md has no section \"## Stand\""];
  const config = JSON.parse(readFileSync(path.join(root, "src-tauri/tauri.conf.json"), "utf8"));
  if (!section.includes(`Version ${config.version}`)) errors.push(`README.md: "Stand" does not name the version ${config.version} of tauri.conf.json`);
  for (const view of sidebarViews(readFileSync(path.join(root, "src/App.tsx"), "utf8"))) {
    if (!section.includes(view)) errors.push(`README.md: "Stand" does not name the view "${view}" of the sidebar`);
  }
  return errors;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const errors = existsSync(path.join(ROOT, "README.md")) ? readmeErrors(ROOT) : ["README.md is missing"];
  for (const error of errors) console.log(error);
  console.log(`readme: ${errors.length === 0 ? "ok" : `${errors.length} error(s)`}`);
  process.exit(errors.length === 0 ? 0 : 1);
}
