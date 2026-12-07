// The rules of the chat in four steps: what stands open beside the talk, how the chats are grouped by their last
// question, and after which sentence of an answer each mark of a source stands.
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

const AMOUNT = /\d{1,3}(?:\.\d{3})*,\d{2}\s?€/g;

/**
 * The answer as sentences, each with the sources its amounts carry, so a mark stands after the sentence it proves; the
 * sources no sentence names stand after the last one. Indexes are those of the answer's sources.
 */
export function sentencesWithMarks(text: string, proofs: { amount: string; sources: number[] }[], sources: number): { text: string; marks: number[] }[] {
  // A sentence ends at a mark followed by a space or the end, never at the point inside "2.594,40 €".
  const parts = text.match(/[\s\S]+?(?:[.!?]+(?=\s|$)\s*|\n+|$)/g) ?? [text];
  const used = new Set<number>();
  const out = parts.map((part) => {
    const marks: number[] = [];
    for (const amount of part.match(AMOUNT) ?? []) {
      for (const source of proofs.find((proof) => proof.amount === comparable(amount))?.sources ?? []) {
        if (!marks.includes(source)) marks.push(source);
        used.add(source);
      }
    }
    return { text: part, marks };
  });
  const rest = Array.from({ length: sources }, (_, at) => at).filter((at) => !used.has(at));
  const last = out.at(-1);
  if (last) last.marks.push(...rest);
  return out;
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

/** An amount as the core compares it: without sign and spaces. */
function comparable(amount: string): string {
  return amount.replace(/^[-+−]/, "").replace(/[\s ]/g, "");
}
