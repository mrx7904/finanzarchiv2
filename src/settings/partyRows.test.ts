import { describe, expect, it } from "vitest";
import { categoryMark, findParties, partyListOf, undoEnds } from "./partyRows";

describe("the page Partner", () => {
  const parties = [
    { name: "Beispiel Markt", spellings: ["BEISPIEL MARKT GMBH", "Beispiel-Markt Filiale 12"] },
    { name: "Bäckerei Muster", spellings: ["Muster Bäckerei"] },
  ];

  it("finds a party by its name or a spelling", () => {
    expect(findParties(parties, "filiale").map((party) => party.name)).toEqual(["Beispiel Markt"]);
    expect(findParties(parties, "backerei").map((party) => party.name)).toEqual(["Bäckerei Muster"]);
    expect(findParties(parties, "  ").length).toBe(2);
    expect(findParties(parties, "markt gmbh").length).toBe(1);
  });

  it("marks who chose the category", () => {
    expect(categoryMark("model", 3)).toBe("vom Modell");
    expect(categoryMark("owner", 3)).toBe("von dir");
    expect(categoryMark(null, 3)).toBe("von dir");
    expect(categoryMark("model", null)).toBeNull();
  });

  it("keeps nothing of a list that could not be read, and says why", () => {
    const failed = { status: "error", error: { message: "Das ließ sich nicht laden." } } as const;
    const categoriesFailed = partyListOf({ status: "ok", data: parties }, failed);
    expect(categoriesFailed).toEqual({ parties, categories: null, unread: "Das ließ sich nicht laden." });
    const partiesFailed = partyListOf(failed, { status: "ok", data: ["Lebensmittel"] });
    expect(partiesFailed).toEqual({ parties: null, categories: ["Lebensmittel"], unread: "Das ließ sich nicht laden." });
    expect(partyListOf({ status: "ok", data: parties }, { status: "ok", data: [] }).unread).toBeNull();
  });

  it("takes Rückgängig away when the core refuses it, and keeps it after a fault of the app", () => {
    expect(undoEnds({ status: "ok" })).toBe(true);
    expect(undoEnds({ status: "error", error: { kind: "refused" } })).toBe(true);
    expect(undoEnds({ status: "error", error: { kind: "unchanged" } })).toBe(true);
    expect(undoEnds({ status: "error", error: { kind: "internal" } })).toBe(false);
  });
});
