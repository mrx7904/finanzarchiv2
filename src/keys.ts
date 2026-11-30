// Every key of the app in one table (#72): the handlers ask it whether a key press is theirs, and Einstellungen › Über
// lists it, so the list cannot go stale. "mod" is Strg on Windows and ⌘ on the Mac.

type Mod = "mod" | "alt" | "shift";

export type KeyEntry = {
  /** The keys as `KeyboardEvent.key` names them, any of them. */
  keys: string[];
  mods?: Mod[];
  /** What the key does, and where. */
  what: string;
  where: string;
};

export const KEYS = {
  quickSearch: { keys: ["k"], mods: ["mod"], what: "Schnellsuche", where: "Überall" },
  find: { keys: ["f"], mods: ["mod"], what: "In die Suche der Ansicht", where: "Dokumente, Umsätze, Partner" },
  sidebar: { keys: ["b"], mods: ["mod"], what: "Seitenleiste ein- und ausklappen", where: "Überall" },
  larger: { keys: ["+", "="], mods: ["mod"], what: "Größer", where: "Überall" },
  smaller: { keys: ["-"], mods: ["mod"], what: "Kleiner", where: "Überall" },
  normal: { keys: ["0"], mods: ["mod"], what: "Normale Größe", where: "Überall" },
  back: { keys: ["ArrowLeft"], mods: ["alt"], what: "Zurück", where: "Überall" },
  rows: { keys: ["ArrowUp", "ArrowDown"], what: "Zeile wählen", where: "Listen" },
  ends: { keys: ["Home", "End"], what: "Erste oder letzte Zeile", where: "Listen" },
  several: { keys: ["Klick"], mods: ["mod"], what: "Mehrere wählen, Umschalt+Klick einen Bereich", where: "Dokumente, Umsätze" },
  open: { keys: ["Enter"], what: "Öffnen im Programm des Systems", where: "Dokumente" },
  large: { keys: [" "], what: "Groß lesen", where: "Dokumente" },
  remove: { keys: ["Delete", "Backspace"], what: "Löschen …", where: "Dokumente" },
  pages: { keys: ["ArrowLeft", "ArrowRight", "PageUp", "PageDown"], what: "Seite zurück und weiter", where: "Groß lesen" },
  next: { keys: ["j"], what: "Nächste Frage", where: "Prüfen" },
  previous: { keys: ["k"], what: "Vorige Frage", where: "Prüfen" },
  answer: { keys: ["1", "2", "3", "4", "5", "6", "7", "8", "9"], what: "Lesart wählen", where: "Prüfen" },
  focus: { keys: ["f"], what: "Fokus ein und aus", where: "Prüfen" },
  close: { keys: ["Escape"], what: "Schließen oder zurück", where: "Prüfen, Groß lesen, Dialoge" },
} satisfies Record<string, KeyEntry>;

export type KeyId = keyof typeof KEYS;

/** Whether a key press is the entry's: one of its keys with exactly its modifiers (Umschalt is free unless named). */
export function isKey(id: KeyId, event: { key: string; ctrlKey: boolean; metaKey: boolean; altKey: boolean; shiftKey: boolean }): boolean {
  const entry: KeyEntry = KEYS[id];
  const mods = entry.mods ?? [];
  const mod = event.ctrlKey || event.metaKey;
  if (mods.includes("mod") !== mod || mods.includes("alt") !== event.altKey) return false;
  if (mods.includes("shift") && !event.shiftKey) return false;
  const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;
  return entry.keys.includes(key);
}

const NAMES: Record<string, string> = {
  ArrowUp: "↑",
  ArrowDown: "↓",
  ArrowLeft: "←",
  ArrowRight: "→",
  Home: "Pos1",
  End: "Ende",
  PageUp: "Bild↑",
  PageDown: "Bild↓",
  Delete: "Entf",
  Backspace: "⌫",
  Escape: "Esc",
  " ": "Leertaste",
};

/** The keys of an entry as the owner reads them, "Strg+K" or "⌘K", several keys joined by " ". */
export function keyLabel(entry: KeyEntry, mac: boolean): string {
  const mods = (entry.mods ?? []).map((one) => (one === "mod" ? (mac ? "⌘" : "Strg+") : one === "alt" ? (mac ? "⌥" : "Alt+") : mac ? "⇧" : "Umschalt+"));
  const keys = entry.keys.filter((key, at) => !(key === "=" && entry.keys[at - 1] === "+")).filter((key) => !(mac && key === "Delete") && !(!mac && key === "Backspace"));
  const shown = keys.length > 4 ? [`${keys[0]}…${keys.at(-1)}`] : keys.map((key) => NAMES[key] ?? (key.length === 1 ? key.toUpperCase() : key));
  return shown.map((key) => mods.join("") + key).join(" ");
}
