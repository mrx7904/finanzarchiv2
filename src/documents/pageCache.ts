// The pages the window already has. A page asked twice at one width is one call of the core: the second view of
// a page, a thumbnail shown in two places, or a component mounted again gets the answer of the first. A failed page is
// not kept, so the next view asks again.
import { convertFileSrc } from "@tauri-apps/api/core";

type Answer = { status: "ok"; data: string } | { status: "error"; error: unknown };
type Ask = (document: number, page: number, width: number) => Promise<Answer>;

/** Enough for the pages of a few documents at two sizes, small enough that the window stays light. */
const KEPT = 48;
const pages = new Map<string, Promise<string | null>>();

/** The page as a data URL, or `null` when the core could not render it. */
export function loadPage(document: number, page: number, width: number, ask: Ask): Promise<string | null> {
  const key = `${document}:${page}:${width}`;
  const known = pages.get(key);
  if (known) {
    // Read again, so it is the last to go.
    pages.delete(key);
    pages.set(key, known);
    return known;
  }
  // A page that cannot be had shows "Keine Vorschau", whatever the reason, and is asked again on the next view.
  const loading = ask(document, page, width).then(
    (answer) => (answer.status === "ok" ? source(answer.data) : null),
    () => null,
  );
  pages.set(key, loading);
  void loading.then((loaded) => {
    if (loaded === null) pages.delete(key);
  });
  while (pages.size > KEPT) {
    const oldest = pages.keys().next().value;
    if (oldest === undefined) break;
    pages.delete(oldest);
  }
  return loading;
}

/**
 * The core answers with the path of the cached file, loaded through the asset protocol, or with a data URL when it
 * could not cache the page.
 */
export function source(answer: string): string {
  return answer.startsWith("data:") ? answer : convertFileSrc(answer);
}

/** For the tests: forget every page. */
export function forgetPages() {
  pages.clear();
}
