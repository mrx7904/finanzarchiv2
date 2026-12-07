// What the page "Modell" derives from the status of the core.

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

/** The name, the size, and the measured default marked. */
export function modelLabel(model: { name: string; size: string; default: boolean }): string {
  return `${model.name} · ${model.size}${model.default ? " · Standard" : ""}`;
}
