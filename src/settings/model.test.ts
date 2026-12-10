import { describe, expect, it } from "vitest";
import { chatOptions, modelLabel, setupSteps } from "./model";

describe("the page Modell", () => {
  it("leads through a missing Ollama in three steps and a missing model in one", () => {
    expect(setupSteps({ reached: false, installed: false, name: "beispiel:1b" })).toEqual([
      { text: "Ollama von ollama.com installieren" },
      { text: "Ollama starten" },
      { text: "Modell laden", command: "ollama pull beispiel:1b" },
    ]);
    expect(setupSteps({ reached: true, installed: false, name: "beispiel:1b" })).toEqual([{ text: "Modell laden", command: "ollama pull beispiel:1b" }]);
    expect(setupSteps({ reached: true, installed: true, name: "beispiel:1b" })).toEqual([]);
  });

  it("marks the default", () => {
    expect(modelLabel({ name: "beispiel:1b", size: "812 MB", default: true })).toBe("beispiel:1b · 812 MB · Standard");
    expect(modelLabel({ name: "zweites:7b", size: "4,1 GB", default: false })).toBe("zweites:7b · 4,1 GB");
  });

  it("offers the chat the model that reads first, then the models of this machine, its own missing one marked", () => {
    const here = [{ name: "liest:12b", size: "8,1 GB", default: true }, { name: "fragt:4b", size: "3,3 GB", default: false }];
    expect(chatOptions({ name: "liest:12b", chatName: "liest:12b", chatOwn: false }, here)).toEqual([
      { value: "", label: "Wie beim Lesen · liest:12b" },
      { value: "liest:12b", label: "liest:12b · 8,1 GB · Standard" },
      { value: "fragt:4b", label: "fragt:4b · 3,3 GB" },
    ]);
    expect(chatOptions({ name: "liest:12b", chatName: "weg:9b", chatOwn: true }, here).map((one) => one.label)).toEqual(["Wie beim Lesen · liest:12b", "weg:9b · fehlt", "liest:12b · 8,1 GB · Standard", "fragt:4b · 3,3 GB"]);
  });
});
