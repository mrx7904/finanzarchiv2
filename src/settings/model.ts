// What the page "Modell" (#67) derives from the status of the core, kept pure for its tests.

export type SetupStep = { text: string; command?: string };

/**
 * What to do when the model is not ready, in at most three steps with the command to copy. The app installs nothing
 * by itself (knowledge/decision-model.md).
 */
export function setupSteps(status: { reached: boolean; installed: boolean; name: string }): SetupStep[] {
  if (status.installed) return [];
  if (!status.reached)
    return [
      { text: "Ollama von ollama.com installieren" },
      { text: "Ollama starten" },
      { text: "Modell laden", command: `ollama pull ${status.name}` },
    ];
  return [{ text: "Modell laden", command: `ollama pull ${status.name}` }];
}

/** The label of a model in the list: its name, its size, and the measured default marked. */
export function modelLabel(model: { name: string; size: string; default: boolean }): string {
  return `${model.name} · ${model.size}${model.default ? " · Standard" : ""}`;
}

/** "3 Dokumente warten auf das Modell", nothing when none waits. */
export function waitingLine(waiting: number): string | null {
  if (waiting === 0) return null;
  return waiting === 1 ? "1 Dokument wartet" : `${waiting.toLocaleString("de-DE")} Dokumente warten`;
}
