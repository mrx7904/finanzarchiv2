import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import { readmeErrors, sidebarViews } from "./check-readme.mjs";

const roots = [];
afterAll(() => roots.forEach((root) => rmSync(root, { recursive: true, force: true })));

/** A tree with a README whose "Stand" is `stand`, the version 1.2.3 and the views `views` of the sidebar. */
function tree(stand, views) {
  const root = mkdtempSync(path.join(tmpdir(), "check-readme-"));
  roots.push(root);
  const write = (file, text) => {
    mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
    writeFileSync(path.join(root, file), text);
  };
  write("README.md", `# App\n\n## Stand\n\n${stand}\n\n## Aufbau\n`);
  write("src-tauri/tauri.conf.json", JSON.stringify({ version: "1.2.3" }));
  write("src/views.ts", `export const VIEW_GROUPS = [\n  [\n${views}\n  ],\n];\n`);
  return root;
}

describe("the step that holds the README to the app", () => {
  it("reads a view of the sidebar in any order of its keys", () => {
    expect(sidebarViews('    { label: "Konten", id: "accounts", icon: "card" },\n    { icon: "home", id: "start", label: "Start" },')).toEqual(["Konten", "Start", "Einstellungen"]);
  });

  it("reads the views where the sidebar takes them from", () => {
    const root = tree("Version 1.2.3. Start und Einstellungen.", '    { id: "accounts", label: "Konten", icon: "card" },');

    expect(readmeErrors(root)).toEqual(['README.md: "Stand" does not name the view "Konten" of the sidebar']);
  });

  it("takes no version with a further figure for the version", () => {
    const root = tree("Version 1.2.30. Einstellungen.", "");

    expect(readmeErrors(root)).toEqual(['README.md: "Stand" does not name the version 1.2.3 of tauri.conf.json']);
  });

  it("takes no word that only begins with a view for the view", () => {
    const root = tree("Version 1.2.3. Kontenrahmen und Einstellungen.", '    { id: "accounts", label: "Konten", icon: "card" },');

    expect(readmeErrors(root)).toEqual(['README.md: "Stand" does not name the view "Konten" of the sidebar']);
  });

  it("passes a Stand that names the version and every view as words of their own", () => {
    const root = tree("Version 1.2.3. **Konten** und **Einstellungen**.", '    { id: "accounts", label: "Konten", icon: "card" },');

    expect(readmeErrors(root)).toEqual([]);
  });
});
