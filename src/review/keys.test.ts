import { describe, expect, it, vi } from "vitest";
import { finishedLine, minutesSince, questionLine, reviewKey, reviewPath } from "./keys";

const list = { count: 3, index: 1, open: false, readings: 0 };

describe("the keys of Prüfen", () => {
  it("moves with J and K within the list and opens with Enter", () => {
    expect(reviewKey("j", list)).toEqual({ kind: "move", index: 2 });
    expect(reviewKey("J", { ...list, index: 2 })).toEqual({ kind: "move", index: 2 });
    expect(reviewKey("k", list)).toEqual({ kind: "move", index: 0 });
    expect(reviewKey("k", { ...list, index: 0 })).toEqual({ kind: "move", index: 0 });
    expect(reviewKey("Enter", list)).toEqual({ kind: "open" });
    expect(reviewKey("x", list)).toEqual({ kind: "none" });
    expect(reviewKey("j", { ...list, count: 0 })).toEqual({ kind: "none" });
  });

  it("picks a reading with 1 and 2 when a question is open, and goes back with Escape", () => {
    const open = { ...list, open: true, readings: 2 };
    expect(reviewKey("1", open)).toEqual({ kind: "pick", reading: 0 });
    expect(reviewKey("2", open)).toEqual({ kind: "pick", reading: 1 });
    expect(reviewKey("3", open)).toEqual({ kind: "none" });
    expect(reviewKey("j", open)).toEqual({ kind: "none" });
    expect(reviewKey("Escape", open)).toEqual({ kind: "back" });
  });

  it("presses Ja with Enter and Nein with N while a question is open, never in the list", () => {
    const open = { ...list, open: true };
    expect(reviewKey("Enter", open)).toEqual({ kind: "press", answer: "yes" });
    expect(reviewKey("n", open)).toEqual({ kind: "press", answer: "no" });
    expect(reviewKey("N", open)).toEqual({ kind: "press", answer: "no" });
    expect(reviewKey("n", list)).toEqual({ kind: "none" });
  });

  it("builds the path with each earlier segment a way back", () => {
    const back = { toStart: vi.fn(), toGroup: vi.fn() };
    const path = reviewPath("Bruttobetrag ungleich gelesen", "rechnung.pdf", back);
    expect(path.map((segment) => segment.label)).toEqual(["Prüfen", "Bruttobetrag ungleich gelesen", "rechnung.pdf"]);
    path[0]?.onSelect?.();
    path[1]?.onSelect?.();
    expect(back.toStart).toHaveBeenCalledOnce();
    expect(back.toGroup).toHaveBeenCalledOnce();
    expect(path[2]?.onSelect).toBeUndefined();
    expect(reviewPath(null, null, back)).toEqual([{ label: "Prüfen", onSelect: undefined }]);
  });
});

describe("Der Reihe nach prüfen", () => {
  it("names the question it stands at", () => {
    expect(questionLine(0, 12)).toBe("Frage 1 von 12");
  });
});

describe("the end of a run through the questions", () => {
  it("says how many questions took how long", () => {
    expect(finishedLine(1, 0)).toBe("1 Frage in weniger als einer Minute beantwortet.");
    expect(finishedLine(7, 1)).toBe("7 Fragen in 1 Minute beantwortet.");
    expect(finishedLine(1200, 60)).toBe("1.200 Fragen in 60 Minuten beantwortet.");
  });

  it("leaves the time out when the owner was away in between", () => {
    expect(finishedLine(7, 61)).toBe("7 Fragen beantwortet.");
  });

  it("counts whole minutes", () => {
    expect(minutesSince(1_000, 60_999)).toBe(0);
    expect(minutesSince(1_000, 61_000)).toBe(1);
  });
});
