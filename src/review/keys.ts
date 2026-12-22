import type { AnswerKind } from "../bindings";
import { KEYS } from "../keys";

/**
 * Where the owner is in "Prüfen": a list with a chosen row, or one question. `readings` is how many readings the
 * number keys may pick, 0 while they pick none.
 */
type ReviewPlace = { count: number; index: number; open: boolean; readings: number };

type ReviewAction = { kind: "move"; index: number } | { kind: "open" } | { kind: "back" } | { kind: "pick"; reading: number } | { kind: "press"; answer: "yes" | "no" } | { kind: "none" };

/** The highest key of a digit, so at most nine readings are picked by their number. */
const MOST_DIGIT = 9;

export function reviewKey(key: string, place: ReviewPlace): ReviewAction {
  if (key === "Escape") return { kind: "back" };
  if (place.open) {
    const reading = Number.parseInt(key, 10) - 1;
    if (Number.isInteger(reading) && reading >= 0 && reading < Math.min(place.readings, MOST_DIGIT)) return { kind: "pick", reading };
    if (key === KEYS.yes.keys[0]) return { kind: "press", answer: "yes" };
    if (key.toLowerCase() === KEYS.no.keys[0]) return { kind: "press", answer: "no" };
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

const MS_PER_MINUTE = 60_000;

/** The whole minutes since `start`, both in milliseconds. */
export function minutesSince(start: number, now: number): number {
  return Math.floor((now - start) / MS_PER_MINUTE);
}

/** Past an hour the owner did something else between two answers, and the time says nothing. */
const MINUTES_TOLD = 60;

/** "7 Fragen in 3 Minuten beantwortet." */
export function finishedLine(answered: number, minutes: number): string {
  const questions = answered === 1 ? "1 Frage" : `${answered.toLocaleString("de-DE")} Fragen`;
  if (minutes > MINUTES_TOLD) return `${questions} beantwortet.`;
  const time = minutes < 1 ? "weniger als einer Minute" : minutes === 1 ? "1 Minute" : `${minutes.toLocaleString("de-DE")} Minuten`;
  return `${questions} in ${time} beantwortet.`;
}

/** Whether the number keys pick a reading: the bookings of a payment and the dates offered for a document, at once. */
export function picksByNumber(kind: AnswerKind): boolean {
  return kind === "link" || kind === "missingDate" || kind === "date";
}
