import { describe, expect, it } from "vitest";
import { lookNow, moreDocuments, newsTitle } from "./lastVisit";

function memory(): Pick<Storage, "getItem" | "setItem" | "removeItem"> {
  const kept = new Map<string, string>();
  return { getItem: (key) => kept.get(key) ?? null, setItem: (key, value) => void kept.set(key, value), removeItem: (key) => void kept.delete(key) };
}

describe("when the owner looked last", () => {
  it("is nothing at first, stays through a visit and is the end of it at the next", () => {
    const store = memory();
    expect(lookNow(new Date("2026-10-30T08:00:00Z"), store)).toBeNull();
    expect(lookNow(new Date("2026-10-30T09:30:00Z"), store)).toBeNull();
    const evening = lookNow(new Date("2026-10-30T18:00:00Z"), store);
    expect(evening).toBe("2026-10-30T09:30:00.000Z");
    expect(lookNow(new Date("2026-10-30T18:01:00Z"), store)).toBe(evening);
    expect(lookNow(new Date("2026-10-31T08:00:00Z"), store)).toBe("2026-10-30T18:01:00.000Z");
  });

  it("starts anew where what is stored is no moment", () => {
    const store = memory();
    store.setItem("finanzarchiv.layout.start.seen", "gestern");
    store.setItem("finanzarchiv.layout.start.since", "vorgestern");
    expect(lookNow(new Date("2026-10-30T08:00:00Z"), store)).toBeNull();
  });
});

describe("the title of the news", () => {
  const now = new Date(2026, 9, 31, 18, 0);
  it("says since when", () => {
    expect(newsTitle(new Date(2026, 9, 31, 8, 5).toISOString(), true, now)).toBe("Neu seit 08:05 Uhr");
    expect(newsTitle(new Date(2026, 9, 30, 23, 50).toISOString(), true, now)).toBe("Neu seit gestern");
    // The clock changed on 25 October.
    expect(newsTitle(new Date(2026, 9, 24, 12, 0).toISOString(), true, now)).toBe("Neu seit dem 24.10.");
    expect(newsTitle(null, true, now)).toBe("Neu in den letzten 7 Tagen");
    expect(newsTitle(null, false, now)).toBe("Zuletzt gekommen");
  });

  it("counts the documents not named", () => {
    expect(moreDocuments(1)).toBe("und 1 weiteres Dokument");
    expect(moreDocuments(56)).toBe("und 56 weitere Dokumente");
  });
});
