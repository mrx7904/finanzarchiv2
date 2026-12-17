// What the page "Partner" derives from the rows of the core.
import type { CategoryBy, ErrorKind } from "../bindings";

/** The parties whose name or a spelling holds every word of the search, folded like the core folds a spelling. */
export function findParties<T extends { name: string; spellings: string[] }>(parties: T[], search: string): T[] {
  const words = fold(search).split(" ").filter(Boolean);
  if (words.length === 0) return parties;
  return parties.filter((party) => {
    const text = fold([party.name, ...party.spellings].join(" "));
    return words.every((word) => text.includes(word));
  });
}

function fold(text: string): string {
  return text
    .toLowerCase()
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .replace(/[^a-z0-9ß]+/g, " ")
    .trim();
}

/** Who chose the category: "von dir" or "vom Modell", nothing without one. */
export function categoryMark(by: CategoryBy | null | undefined, category: number | null | undefined): string | null {
  if (category === null || category === undefined) return null;
  return by === "model" ? "vom Modell" : "von dir";
}

type Answer<T> = { status: "ok"; data: T } | { status: "error"; error: { message: string } };

/** The parties and the categories as the core gave them: a list that failed is `null`, and `unread` says why, the parties' sentence first. */
export function partyListOf<P, C>(listed: Answer<P[]>, known: Answer<C[]>): { parties: P[] | null; categories: C[] | null; unread: string | null } {
  return {
    parties: listed.status === "ok" ? listed.data : null,
    categories: known.status === "ok" ? known.data : null,
    unread: listed.status === "error" ? listed.error.message : known.status === "error" ? known.error.message : null,
  };
}

/** Whether "Rückgängig" goes after it was pressed: the change was taken back, or the core refused it or found nothing to take back, which a second press would meet again. */
export function undoEnds(result: { status: "ok" } | { status: "error"; error: { kind: ErrorKind } }): boolean {
  return result.status === "ok" || result.error.kind === "refused" || result.error.kind === "unchanged";
}
