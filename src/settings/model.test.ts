import { describe, expect, it } from "vitest";
import { modelLabel, setupSteps, waitingLine } from "./model";

describe("the page Modell (#67)", () => {
  it("leads through a missing Ollama in three steps and a missing model in one", () => {
    expect(setupSteps({ reached: false, installed: false, name: "beispiel:1b" })).toEqual([
      { text: "Ollama von ollama.com installieren" },
      { text: "Ollama starten" },
      { text: "Modell laden", command: "ollama pull beispiel:1b" },
    ]);
    expect(setupSteps({ reached: true, installed: false, name: "beispiel:1b" })).toEqual([{ text: "Modell laden", command: "ollama pull beispiel:1b" }]);
    expect(setupSteps({ reached: true, installed: true, name: "beispiel:1b" })).toEqual([]);
  });

  it("marks the default and counts what waits", () => {
    expect(modelLabel({ name: "beispiel:1b", size: "812 MB", default: true })).toBe("beispiel:1b · 812 MB · Standard");
    expect(modelLabel({ name: "zweites:7b", size: "4,1 GB", default: false })).toBe("zweites:7b · 4,1 GB");
    expect(waitingLine(0)).toBeNull();
    expect(waitingLine(1)).toBe("1 Dokument wartet");
    expect(waitingLine(3)).toBe("3 Dokumente warten");
  });
});
