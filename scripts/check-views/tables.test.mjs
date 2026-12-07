import { describe, expect, it } from "vitest";
import { tokenPixels } from "./tables.mjs";

describe("the tables of the check of the views", () => {
  it("reads the pixels of a token of tokens.css, and no token whose name only ends like it", () => {
    const css = ":root {\n  --table-row-most: 2400px;\n  --row-most: 1200px;\n}\n";

    expect(tokenPixels(css, "--row-most")).toBe(1200);
    expect(tokenPixels(css, "--table-row-most")).toBe(2400);
  });

  it("gives no number for a token that is missing, where the rules of the row width would pass in silence", () => {
    expect(tokenPixels(":root {\n  --table-row-most: 2400px;\n}\n", "--row-most")).toBeNull();
  });
});
