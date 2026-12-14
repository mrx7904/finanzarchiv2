import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { Documents } from "./Documents";

describe("Documents", () => {
  it("says in the panel of the values that no document is chosen", () => {
    const html = renderToStaticMarkup(<Documents />);
    const values = html.slice(html.indexOf('aria-label="Angaben"'));
    expect(values).toContain("Kein Dokument gewählt");
  });
});
