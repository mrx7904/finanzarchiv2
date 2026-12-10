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

/**
 * The chat's choices: the model that reads first, as "Wie beim Lesen" with the empty value, then the models Ollama
 * holds, the chat's own first as missing where Ollama does not hold it.
 */
export function chatOptions(status: { name: string; chatName: string; chatOwn: boolean }, models: { name: string; size: string; default: boolean }[]): { value: string; label: string }[] {
  const own = status.chatOwn && !models.some((one) => one.name === status.chatName) ? [{ name: status.chatName, size: "fehlt", default: false }] : [];
  return [{ value: "", label: `Wie beim Lesen · ${status.name}` }, ...[...own, ...models].map((one) => ({ value: one.name, label: modelLabel(one) }))];
}
