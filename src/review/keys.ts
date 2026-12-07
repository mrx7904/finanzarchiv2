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

/**
 * The questions in the order "Der Reihe nach prüfen" goes: the reasons in their order, inside a reason its documents
 * in theirs, each document once (a document waiting for two reasons is asked where it comes first).
 */
export function inSequence<Q extends { document: number }>(groups: { key: string }[], byKey: Record<string, Q[]>): Q[] {
  const seen = new Set<number>();
  const order: Q[] = [];
  for (const group of groups) {
    for (const question of byKey[group.key] ?? []) {
      if (seen.has(question.document)) continue;
      seen.add(question.document);
      order.push(question);
    }
  }
  return order;
}

export function questionLine(index: number, count: number): string {
  return `Frage ${index + 1} von ${count}`;
}

/**
 * How a question is answered, read from its key once:
 * - "kind": a button per kind;
 * - "link": the bookings of a payment, picked by their number, or "Keine davon";
 * - "pair": a receipt and an invoice of another gross, the invoice the one reading, the answer yes or no;
 * - "paidBy": an overdue invoice another person may have paid, the person the reader of each transfer;
 * - "missingDate": a filed document without a date, asked for it or left without one;
 * - "date": a date that cannot be the document's own, asked the same way with the dates the core offers;
 * - "duplicate": yes, or the double deleted;
 * - "undone": a filing undone or a statement that does not add up, filed or held back;
 * - "check": yes, or no and the value that is right.
 */
export type AnswerKind = "kind" | "link" | "pair" | "paidBy" | "missingDate" | "date" | "duplicate" | "undone" | "check";

export function answerKind(key: string): AnswerKind {
  if (key === "check:kind") return "kind";
  if (key === "link:choose") return "link";
  if (key === "link:pair") return "pair";
  if (key === "link:paid-by") return "paidBy";
  if (key === "link:date") return "missingDate";
  if (key.startsWith("check:date")) return "date";
  if (key === "check:duplicate") return "duplicate";
  if (key === "check:undone" || key === "check:balance") return "undone";
  return "check";
}

/** Whether the number keys pick a reading: the bookings of a payment and the dates offered for a document, at once. */
export function picksByNumber(kind: AnswerKind): boolean {
  return kind === "link" || kind === "missingDate" || kind === "date";
}
