// What the page "Partner" (#66) derives from the rows of the core, kept pure for its tests.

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

/** Who chose the category (FA-46): "von dir" or "vom Modell", nothing without one. */
export function categoryMark(by: string | null | undefined, category: number | null | undefined): string | null {
  if (category === null || category === undefined) return null;
  return by === "model" ? "vom Modell" : "von dir";
}
