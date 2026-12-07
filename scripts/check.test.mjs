import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import { checkLinks, withPdfium } from "./check.mjs";
import { ROOT } from "./root.mjs";

const root = mkdtempSync(path.join(tmpdir(), "check-"));
afterAll(() => rmSync(root, { recursive: true, force: true }));

describe("the check", () => {
  it("names a link whose escape does not decode as one error of the step links", () => {
    writeFileSync(path.join(root, "broken.md"), "[a page](page%zz.md)\n");

    expect(checkLinks(root, ["broken.md"])).toEqual(["broken.md: broken link page%zz.md, its % does not decode"]);
  });

  it("names a PDFium that could not be fetched as one error and leaves out the step that needs it", () => {
    const steps = [{ name: "cargo fmt", cwd: "src-tauri" }, { name: "cargo test", cwd: "src-tauri", pdfium: true }];

    expect(withPdfium(ROOT, steps, () => false)).toEqual({ steps: [steps[0]], errors: ["cargo test did not run: PDFium could not be fetched"] });
  });

  it("fetches nothing when no step needs PDFium", () => {
    const steps = [{ name: "lint", cwd: "." }];

    expect(withPdfium(ROOT, steps, () => false)).toEqual({ steps, errors: [] });
  });
});
