// The way to an answer as lines (knowledge/decision-views.md, "The way to an answer"): built from what the core tells
// while a question runs and from what an answer keeps, so both read the same and one piece draws them.
import type { ChatMessageRow, ChatReply, ChatStep } from "../bindings";
import { AMOUNT } from "./panes";

/** What the core told while a question runs, kept for the chat it was asked in. Times are moments in ms. */
export type Live = {
  /** For a reply to a question back the owner's own text of it, empty for choices alone. */
  question: string;
  /** The reply to a question back it runs, none for a question. */
  reply?: ChatReply | null;
  /** The chat it was asked in, none for a new chat. */
  chat: number | null;
  since: number;
  /** When the last thing was told, for the time of "Überlegt". */
  lastAt: number;
  loading: number | null;
  loadedMs: number | null;
  steps: ChatStep[];
  call: { tool: string; chips: string[]; since: number } | null;
  /** What the model thought since its last call. */
  thinking: string;
  thinkingSince: number | null;
  text: string;
  textSince: number | null;
  corrected: string[];
  end: { kind: "stopped"; at: number } | { kind: "failed"; at: number; failure: string } | null;
};

/** What the core tells, as the window hears it. */
export type Told =
  | { kind: "loading" }
  | { kind: "loaded"; ms: number }
  | { kind: "thinking"; text: string }
  | { kind: "call"; tool: string; chips: string[] }
  | { kind: "step"; step: ChatStep }
  | { kind: "writing"; text: string }
  | { kind: "again"; amounts: string[] }
  | { kind: "stopped" }
  | { kind: "failed"; failure: string };

export type WayLine =
  | { kind: "asked"; ms: number }
  | { kind: "loading"; ms: number | null; running: boolean }
  | { kind: "thought"; text: string; ms: number | null; running: boolean }
  | { kind: "pondering"; ms: number }
  | { kind: "step"; step: ChatStep; at: number }
  | { kind: "call"; tool: string; chips: string[]; ms: number; halted: boolean }
  | { kind: "corrected"; amounts: string[] }
  | { kind: "writing"; ms: number }
  | { kind: "stopped"; ms: number }
  | { kind: "failed"; text: string };

export function asked(question: string, chat: number | null, now: number): Live {
  return { question, chat, since: now, lastAt: now, loading: null, loadedMs: null, steps: [], call: null, thinking: "", thinkingSince: null, text: "", textSince: null, corrected: [], end: null };
}

/** The live way after one more thing the core told. Nothing is heard after the end. */
export function heard(live: Live, told: Told, now: number): Live {
  if (live.end) return live;
  const at = { ...live, lastAt: now };
  switch (told.kind) {
    case "loading":
      return { ...at, loading: now };
    case "loaded":
      return { ...at, loading: null, loadedMs: told.ms };
    case "thinking":
      return { ...at, thinking: live.thinking + told.text, thinkingSince: live.thinkingSince ?? now };
    // A turn of the model that calls a lookup drops the text it wrote beside the call.
    case "call":
      return { ...at, call: { tool: told.tool, chips: told.chips, since: now }, text: "", textSince: null };
    // The step carries the thinking before its call.
    case "step":
      return { ...at, steps: [...live.steps, told.step], call: null, thinking: "", thinkingSince: null };
    case "writing":
      return { ...at, text: live.text + told.text, textSince: live.textSince ?? now };
    case "again":
      return { ...at, text: "", textSince: null, corrected: told.amounts.length > 0 ? told.amounts : live.corrected };
    case "stopped":
      return { ...at, end: { kind: "stopped", at: now } };
    case "failed":
      return { ...at, end: { kind: "failed", at: now, failure: told.failure } };
  }
}

function stepLines(steps: ChatStep[]): WayLine[] {
  return steps.flatMap((step, at): WayLine[] => [...(step.thinking ? [{ kind: "thought" as const, text: step.thinking, ms: null, running: false }] : []), { kind: "step", step, at }]);
}

/** The way an answer keeps: the loading, each step after what was thought before it, what was thought last, and the amounts the model wrote again. */
export function wayOfAnswer(message: Pick<ChatMessageRow, "steps" | "thinking" | "way">): WayLine[] {
  const lines: WayLine[] = [];
  const loadedMs = message.way.loadedMs ?? null;
  if (loadedMs !== null) lines.push({ kind: "loading", ms: loadedMs, running: false });
  lines.push(...stepLines(message.steps));
  if (message.thinking) lines.push({ kind: "thought", text: message.thinking, ms: null, running: false });
  if (message.way.corrected.length > 0) lines.push({ kind: "corrected", amounts: message.way.corrected });
  return lines;
}

/** The way while the question runs, in the order and with the words the answer will keep, then what runs now. */
export function wayOfLive(live: Live, now: number): WayLine[] {
  const until = live.end?.at ?? now;
  const lines: WayLine[] = [];
  if (live.loading !== null || live.loadedMs !== null) lines.push({ kind: "loading", ms: live.loadedMs ?? until - (live.loading ?? until), running: live.loadedMs === null && live.end === null });
  lines.push(...stepLines(live.steps));
  const thinkingRuns = !live.end && !live.call && !live.text;
  if (live.thinking) lines.push({ kind: "thought", text: live.thinking, ms: thinkingRuns ? until - (live.thinkingSince ?? until) : null, running: thinkingRuns });
  if (live.corrected.length > 0) lines.push({ kind: "corrected", amounts: live.corrected });
  lines.push(...nowRunning(live, until));
  if (live.end?.kind === "stopped") lines.push({ kind: "stopped", ms: until - live.since });
  if (live.end?.kind === "failed") lines.push({ kind: "failed", text: live.end.failure });
  return lines;
}

/** What runs at `until`: the lookup, the writing, the thinking without its text, or only the question. */
function nowRunning(live: Live, until: number): WayLine[] {
  if (live.call) return [{ kind: "call", tool: live.call.tool, chips: live.call.chips, ms: until - live.call.since, halted: live.end !== null }];
  if (live.end) return [];
  if (live.text) return [{ kind: "writing", ms: until - (live.textSince ?? until) }];
  if (live.thinking || live.loading !== null) return [];
  if (live.lastAt === live.since) return [{ kind: "asked", ms: until - live.since }];
  return [{ kind: "pondering", ms: until - live.lastAt }];
}

/** The time of a step, the model's and the lookup's. */
export const stepMs = (step: ChatStep) => step.modelMs + step.ms;

/** The whole time of a kept way, its steps where the answer was kept without it. */
export function wholeMs(message: Pick<ChatMessageRow, "steps" | "way">): number {
  return message.way.ms > 0 ? message.way.ms : message.steps.reduce((sum, step) => sum + stepMs(step), 0);
}

/** "6,4 s" */
export function seconds(ms: number): string {
  return `${(ms / 1000).toLocaleString("de-DE", { minimumFractionDigits: 1, maximumFractionDigits: 1 })} s`;
}

/** The parts of a strip of the time: the loading, the model and the archive in their order. */
export type TimePart = { kind: "loading" | "model" | "archive"; ms: number };

export function timeParts(loadedMs: number | null, steps: ChatStep[], wholeMs: number): TimePart[] {
  const parts: TimePart[] = loadedMs ? [{ kind: "loading", ms: loadedMs }] : [];
  for (const step of steps) parts.push({ kind: "model", ms: step.modelMs }, { kind: "archive", ms: step.ms });
  const rest = wholeMs - parts.reduce((sum, part) => sum + part.ms, 0);
  if (rest > 0) parts.push({ kind: "model", ms: rest });
  return parts.filter((part) => part.ms > 0);
}

/** The last sentence of a thinking, or its last `lines` lines. */
export function lastOf(text: string, lines: number | "sentence"): string {
  const trimmed = text.trim();
  if (lines === "sentence") return trimmed.match(/[^.!?\n]+[.!?]*\s*$/)?.[0]?.trim() ?? trimmed;
  return trimmed.split("\n").slice(-lines).join("\n");
}

/** A growing text in pieces, each amount apart, so it can stand in a frame that says it is not checked yet. */
export function withAmounts(text: string): { text: string; amount: boolean }[] {
  const pieces: { text: string; amount: boolean }[] = [];
  let from = 0;
  for (const found of text.matchAll(AMOUNT)) {
    const at = found.index ?? 0;
    if (at > from) pieces.push({ text: text.slice(from, at), amount: false });
    pieces.push({ text: found[0], amount: true });
    from = at + found[0].length;
  }
  if (from < text.length) pieces.push({ text: text.slice(from), amount: false });
  return pieces;
}

/** What a reader of the screen hears once: each step as it ends, the end of the question, and the answer when it came. */
export function announced(live: Live | null, answer: Pick<ChatMessageRow, "checked"> | null): string {
  if (live?.end?.kind === "stopped") return "Gestoppt";
  if (live?.end?.kind === "failed") return live.end.failure;
  const step = live?.steps.at(-1);
  if (step) return [step.tool, ...step.chips, "fertig"].join(" ");
  if (!live && answer) return `Antwort fertig, ${answer.checked} ${answer.checked === 1 ? "Betrag" : "Beträge"} geprüft`;
  return "";
}
