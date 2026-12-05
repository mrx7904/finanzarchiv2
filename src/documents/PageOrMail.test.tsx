// A mail where a view shows a page (#158): its text or its mark, never the page it does not have.
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { PageOrMail } from "./MailText";

const page = <img alt="Seite 1" />;

describe("PageOrMail", () => {
  it("shows the text of a mail where there is room, its mark where there is not, and never the page", () => {
    const large = renderToStaticMarkup(<PageOrMail document={7} fileType="mail" large>{page}</PageOrMail>);
    expect(large).toContain('aria-busy="true"');
    expect(large).not.toContain("Seite 1");
    const small = renderToStaticMarkup(<PageOrMail document={7} fileType="mail" large={false}>{page}</PageOrMail>);
    expect(small).toContain('aria-label="Mail"');
    expect(small).not.toContain("Seite 1");
  });

  it("shows the page of every other document, and of one whose type could not be learned", () => {
    expect(renderToStaticMarkup(<PageOrMail document={7} fileType="pdf" large>{page}</PageOrMail>)).toBe('<img alt="Seite 1"/>');
    expect(renderToStaticMarkup(<PageOrMail document={7} fileType={null} large={false}>{page}</PageOrMail>)).toBe('<img alt="Seite 1"/>');
  });

  it("asks for nothing while the type is not known yet", () => {
    expect(renderToStaticMarkup(<PageOrMail document={7} fileType={undefined} large>{page}</PageOrMail>)).toBe("");
  });
});
