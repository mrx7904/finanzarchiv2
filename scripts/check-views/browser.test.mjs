import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import { cachesOf, launchArguments, pageValue, playwrightChromes } from "./browser.mjs";

const root = mkdtempSync(path.join(tmpdir(), "check-views-browser-"));
afterAll(() => rmSync(root, { recursive: true, force: true }));

describe("the browser of the check of the views", () => {
  it("finds the Chromium of a cache of Playwright in its folder chrome-linux64", () => {
    const chrome = path.join(root, "chromium-1243", "chrome-linux64", "chrome");
    mkdirSync(path.dirname(chrome), { recursive: true });
    writeFileSync(chrome, "");

    expect(playwrightChromes([root])).toContain(chrome);
  });

  it("looks for Playwright's browsers where PLAYWRIGHT_BROWSERS_PATH puts them", () => {
    expect(cachesOf({ PLAYWRIGHT_BROWSERS_PATH: "/opt/browsers" }, "/nowhere")).toContain("/opt/browsers");
  });

  it("starts without the sandbox where the process runs as root, and with it otherwise", () => {
    const asked = { port: 9333, profile: "/tmp/profile" };

    expect(launchArguments({ ...asked, root: true })).toContain("--no-sandbox");
    expect(launchArguments({ ...asked, root: false })).not.toContain("--no-sandbox");
  });

  it("gives the value of a script of the page", () => {
    expect(pageValue({ result: { type: "number", value: 3 } })).toBe(3);
  });

  it("throws the error of a script of the page, so the probe that ran it fails", () => {
    const failed = { result: { type: "object" }, exceptionDetails: { text: "Uncaught", exception: { description: "TypeError: rows is null" } } };

    expect(() => pageValue(failed)).toThrow("TypeError: rows is null");
  });
});
