import { describe, expect, it } from "vitest";
import { droppedLine } from "./DropMark";

describe("the line after a drop (#72)", () => {
  it("says how many files went into the intake", () => {
    expect(droppedLine(0)).toBe("Keine Datei übernommen");
    expect(droppedLine(1)).toBe("1 Datei in den Eingang");
    expect(droppedLine(1200)).toBe("1.200 Dateien in den Eingang");
  });
});
