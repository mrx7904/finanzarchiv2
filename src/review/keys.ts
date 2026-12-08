import type { AnswerKind } from "../bindings";
import { KEYS } from "../keys";

/**
 * Where the owner is in "Prüfen": a list with a chosen row, or one question. `readings` is how many readings the
 * number keys may pick, 0 while they pick none.
 */
type ReviewPlace = { count: number; index: number; open: boolean; readings: number };

type ReviewAction = { kind: "move"; index: number } | { kind: "open" } | { kind: "back" } | { kind: "pick"; reading: number } | { kind: "none" };

/** The highest key of a digit, so at most nine readings are picked by their number. */
const MOST_DIGIT = 9;

export function reviewKey(key: string, place: ReviewPlace): ReviewAction {
  if (key === "Escape") return { kind: "back" };
  if (place.open) {
    const reading = Number.parseInt(key, 10) - 1;
    if (Number.isInteger(reading) && reading >= 0 && reading < Math.min(place.readings, MOST_DIGIT)) return { kind: "pick", reading };
    return { kind: "none" };
  }
  if (place.count === 0) return { kind: "none" };
  switch (key.toLowerCase()) {
    case KEYS.next.keys[0]:
      return { kind: "move", index: Math.min(place.index + 1, place.count - 1) };
    case KEYS.previous.keys[0]:
      return { kind: "move", index: Math.max(place.index - 1, 0) };
    case "enter":
      return { kind: "open" };
    default:
      return { kind: "none" };
  }
}

/** The path in the top bar: "Prüfen › <group> › <document>", each earlier segment leads back. */
export function reviewPath(group: string | null, document: string | null, back: { toStart: () => void; toGroup: () => void }) {
  const path: { label: string; onSelect?: () => void }[] = [{ label: "Prüfen", onSelect: group ? back.toStart : undefined }];
  if (group) path.push({ label: group, onSelect: document ? back.toGroup : undefined });
  if (document) path.push({ label: document });
  return path;
}

/** The key of "Der Reihe nach prüfen": every question of every reason, as one group. */
export const SEQUENCE = "*";

export function questionLine(index: number, count: number): string {
  return `Frage ${index + 1} von ${count}`;
}

/** Whether the number keys pick a reading: the bookings of a payment and the dates offered for a document, at once. */
export function picksByNumber(kind: AnswerKind): boolean {
  return kind === "link" || kind === "missingDate" || kind === "date";
}
