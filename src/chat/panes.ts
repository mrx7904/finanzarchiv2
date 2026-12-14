// The rules of the chat in four steps: what stands open beside the talk, how the chats are grouped by their last
// question, and after which sentence, item or row of an answer each mark of a source stands.
import type { ChatPart } from "../bindings";
import type { Step } from "../ui";
import { localDay } from "../ui/day";

/** "card": the "Aufstellung" is a card in its answer, opened it takes the place of the talk. "tabs": a window with
 *  "Übersicht" and "Buchungen" to switch. "both": a window with both at once. */
export type BreakdownShape = "card" | "tabs" | "both";

type Panes = {
  breakdown: BreakdownShape;
  /** How many "Aufstellungen" stand side by side. */
  windows: number;
  /** "Quellen" as a window of its own. */
  sources: boolean;
};

export function panesOf(step: Step): Panes {
  if (step === "S") return { breakdown: "card", windows: 0, sources: false };
  if (step === "M") return { breakdown: "tabs", windows: 1, sources: false };
  if (step === "L") return { breakdown: "both", windows: 1, sources: true };
  return { breakdown: "both", windows: 2, sources: true };
}

type Group = "Angeheftet" | "Heute" | "Letzte 7 Tage" | "Früher";
const ORDER: Group[] = ["Angeheftet", "Heute", "Letzte 7 Tage", "Früher"];
const WEEK_MS = 7 * 86_400_000;

/** The chats under their groups, by the last question, the pinned ones first; a group without a chat is left out. */
export function chatGroups<T extends { pinned: boolean; lastAsked: string }>(chats: T[], now: Date): { group: Group; chats: T[] }[] {
  // By the owner's day, not the one of UTC.
  const today = localDay(now);
  const week = localDay(new Date(now.getTime() - WEEK_MS));
  const asked = (chat: T) => localDay(new Date(chat.lastAsked));
  const groupOf = (chat: T): Group => (chat.pinned ? "Angeheftet" : asked(chat) >= today ? "Heute" : asked(chat) > week ? "Letzte 7 Tage" : "Früher");
  return ORDER.map((group) => ({ group, chats: chats.filter((chat) => groupOf(chat) === group) })).filter((entry) => entry.chats.length > 0);
}

/** An amount as code writes it in a text, "2.594,40 €". */
export const AMOUNT = /\d{1,3}(?:\.\d{3})*,\d{2}\s?€/g;
const WHOLE_AMOUNT = new RegExp(`^[-+−]?\\s?(?:${AMOUNT.source})$`);

type Proof = { amount: string; sources: number[] };

/** A sentence or an item of a list with the sources its amounts carry, as indexes into the answer's sources. */
export type Marked = { text: string; marks: number[] };

/** `amounts` names the columns whose filled cells are all amounts. */
export type MarkedPart =
  | { kind: "text"; sentences: Marked[] }
  | { kind: "list"; items: Marked[] }
  | { kind: "table"; columns: string[]; rows: { cells: string[]; marks: number[] }[]; amounts: boolean[] };

/**
 * The answer as sentences, each with the sources its amounts carry, so a mark stands after the sentence it proves; the
 * sources no sentence names stand after the last one. Indexes are those of the answer's sources.
 */
export function sentencesWithMarks(text: string, proofs: Proof[], sources: number): Marked[] {
  // A sentence ends at a mark followed by a space or the end, never at the point inside "2.594,40 €".
  const sentences = text.match(/[\s\S]+?(?:[.!?]+(?=\s|$)\s*|\n+|$)/g) ?? [text];
  const out = sentences.map((sentence) => ({ text: sentence, marks: marksOf(sentence, proofs) }));
  out.at(-1)?.marks.push(...restOf(out.map((one) => one.marks), sources));
  return out;
}

/**
 * The parts of an answer, each sentence, item and row with the sources its amounts carry, so a mark stands where the
 * amount it proves stands. The sources no part names stand after the last sentence where the answer ends in text, else
 * in `rest` after the last part.
 */
export function partsWithMarks(parts: ChatPart[], proofs: Proof[], sources: number): { parts: MarkedPart[]; rest: number[] } {
  const marked = parts.map((part) => markedPart(part, proofs));
  const rest = restOf(marked.flatMap(marksOfPart), sources);
  const last = marked.at(-1);
  if (last?.kind !== "text") return { parts: marked, rest };
  last.sentences.at(-1)?.marks.push(...rest);
  return { parts: marked, rest: [] };
}

function markedPart(part: ChatPart, proofs: Proof[]): MarkedPart {
  // No source is left over for one part alone: the rest is reckoned over all parts.
  if (part.kind === "text") return { kind: "text", sentences: sentencesWithMarks(part.text, proofs, 0) };
  if (part.kind === "list") return { kind: "list", items: part.items.map((text) => ({ text, marks: marksOf(text, proofs) })) };
  const rows = part.rows.map((cells) => ({ cells, marks: [...new Set(cells.flatMap((cell) => marksOf(cell, proofs)))] }));
  return { kind: "table", columns: part.columns, rows, amounts: amountColumns(part.columns, part.rows) };
}

function marksOfPart(part: MarkedPart): number[][] {
  if (part.kind === "text") return part.sentences.map((sentence) => sentence.marks);
  if (part.kind === "list") return part.items.map((item) => item.marks);
  return part.rows.map((row) => row.marks);
}

/** The sources of the amounts a text names, each once, in the order they are named. */
function marksOf(text: string, proofs: Proof[]): number[] {
  const named = (text.match(AMOUNT) ?? []).flatMap((amount) => proofs.find((proof) => proof.amount === comparable(amount))?.sources ?? []);
  return [...new Set(named)];
}

/** The sources none of the marks name. */
function restOf(marks: number[][], sources: number): number[] {
  const named = new Set(marks.flat());
  return Array.from({ length: sources }, (_, at) => at).filter((at) => !named.has(at));
}

function amountColumns(columns: string[], rows: string[][]): boolean[] {
  return columns.map((_, at) => {
    const filled = rows.map((row) => row[at]?.trim() ?? "").filter((cell) => cell !== "");
    return filled.length > 0 && filled.every((cell) => WHOLE_AMOUNT.test(cell));
  });
}

/** A mark of a source, `at` its place among the answer's sources. */
export type Mark = { kind: "document"; at: number } | { kind: "booking"; at: number } | { kind: "bookings"; ats: number[] };

/** The marks of a sentence as the owner clicks them: each document alone, the bookings of the sentence as one mark that
 *  opens exactly these bookings in "Umsätze", a single booking as itself. */
export function groupMarks(marks: number[], sources: { document?: number | null; booking?: number | null }[]): Mark[] {
  const bookings = marks.filter((at) => typeof sources[at]?.booking === "number");
  const out: Mark[] = marks.filter((at) => typeof sources[at]?.document === "number").map((at) => ({ kind: "document", at }));
  if (bookings.length === 1) out.push({ kind: "booking", at: bookings[0] ?? 0 });
  if (bookings.length > 1) out.push({ kind: "bookings", ats: bookings });
  return out;
}

/** Whether an amount of a text was checked against a lookup. */
export function isProved(amount: string, proofs: Proof[]): boolean {
  return proofs.some((proof) => proof.amount === comparable(amount));
}

/** An amount as the core compares it: without sign and spaces. */
function comparable(amount: string): string {
  return amount.replace(/^[-+−]/, "").replace(/[\s ]/g, "");
}
