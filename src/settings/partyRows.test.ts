import { describe, expect, it } from "vitest";
import { categoryMark, findParties, partyCounts } from "./partyRows";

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

  it("counts bookings and documents", () => {
    expect(partyCounts({ bookings: 12, documents: 0 })).toBe("12 Buchungen");
    expect(partyCounts({ bookings: 1, documents: 1 })).toBe("1 Buchung · 1 Dokument");
  });

  it("marks who chose the category", () => {
    expect(categoryMark("model", 3)).toBe("vom Modell");
    expect(categoryMark("owner", 3)).toBe("von dir");
    expect(categoryMark(null, 3)).toBe("von dir");
    expect(categoryMark("model", null)).toBeNull();
  });
});
