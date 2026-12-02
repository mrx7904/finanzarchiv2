import { describe, expect, it } from "vitest";
import { categoryMark, findParties } from "./partyRows";

describe("the page Partner (#66)", () => {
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
});
