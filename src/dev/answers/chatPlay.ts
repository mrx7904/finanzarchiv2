// A question of the stand-in played through the states of the way to an answer (knowledge/decision-views.md, "The way
// to an answer"), as the core tells them, with invented values. `&play=<state>` holds it at a state, so the check of
// the views and a person see each without a model: asked, loading, thinking, call, step, second, writing, checked,
// replaced, stopped, failed. Without it the question plays to its checked answer, and "Stoppen" stops it. A reply to a
// question back plays the same way and is kept with its card, a second reply to it is refused as the core refuses it.
import { emit } from "../events";
import type { Args } from "../mockArchive";

const PLAY_MS = 15;
const SLOW_MS = 500;

const groceries = [
  ["28.10.2026", "Supermarkt Nord", "-64,12 €", 2],
  ["24.10.2026", "Bäckerei Korn", "-8,40 €", 6],
  ["21.10.2026", "Markthalle", "-23,75 €", 100],
  ["17.10.2026", "Supermarkt Nord", "-71,03 €", 101],
  ["14.10.2026", "Bioladen Feld", "-18,90 €", 102],
  ["10.10.2026", "Discount Süd", "-42,57 €", 103],
  ["07.10.2026", "Supermarkt Nord", "-55,80 €", 104],
  ["03.10.2026", "Bäckerei Korn", "-6,20 €", 105],
  ["29.09.2026", "Getränke Hof", "-31,45 €", 106],
  ["26.09.2026", "Supermarkt Nord", "-68,34 €", 107],
] as const;
const MONTHS = [["Januar", 31240], ["Februar", 29815], ["März", 34590], ["April", 32208], ["Mai", 35977], ["Juni", 27105], ["Juli", 49830], ["August", 37652], ["September", 34019], ["Oktober", 28782]] as const;
const euro = (cents: number) => `${Math.floor(cents / 100).toLocaleString("de-DE")},${String(cents % 100).padStart(2, "0")} €`;

export const CATEGORY_STEP = {
  tool: "Kategorie",
  asked: "Lebensmittel, 2026",
  chips: ["Lebensmittel", "2026"],
  found: "2026 Ausgaben Lebensmittel: 3.412,18 € in 87 Buchungen",
  ms: 100,
  modelMs: 1600,
  thinking: "Gefragt ist die Summe für Lebensmittel im Jahr 2026. Ich frage die Kategorie für 2026 ab.",
  rows: groceries.map(([day, label, amount, booking]) => ({ day, label, category: "Lebensmittel", account: day.startsWith("21") || day.startsWith("29") ? "Kreditkarte" : "Girokonto", amount, share: null, booking, document: null })),
  count: 87,
  bookings: groceries.map((row) => row[3]),
};
const MONTHS_STEP = {
  tool: "Verlauf",
  asked: "Lebensmittel, 2026",
  chips: ["Lebensmittel", "2026"],
  found: "Lebensmittel 2026 je Monat: höchster Juli 498,30 €, niedrigster Juni 271,05 €",
  ms: 100,
  modelMs: 500,
  thinking: "",
  rows: MONTHS.map(([month, cents]) => ({ day: "", label: `${month} 2026`, category: "", account: "", amount: euro(cents), share: Math.round((cents / 49830) * 100), booking: null, document: null })),
  count: 10,
  bookings: [],
};

const TEXT = "Von Januar bis Oktober 2026 waren es 3.412,18 € in 87 Buchungen. Am meisten im Juli mit 498,30 €, am wenigsten im Juni mit 271,05 €.";
type Played = [event: string, payload: unknown];
const pieces = (text: string): Played[] => text.match(/.{1,12}/g)?.map((piece): Played => ["chat-writing", { text: piece }]) ?? [];

/** What the core tells up to the text, in its order. */
const WAY: Played[] = [
  ["chat-loading", null],
  ["chat-loaded", { ms: 1300 }],
  ["chat-thinking", { text: "Gefragt ist die Summe für Lebensmittel im Jahr 2026. " }],
  ["chat-thinking", { text: "Ich frage die Kategorie für 2026 ab." }],
  ["chat-call-begun", { tool: "Kategorie", asked: "Lebensmittel, 2026", chips: ["Lebensmittel", "2026"] }],
  ["chat-step-done", { step: CATEGORY_STEP }],
  ["chat-call-begun", { tool: "Verlauf", asked: "Lebensmittel, 2026", chips: ["Lebensmittel", "2026"] }],
  ["chat-step-done", { step: MONTHS_STEP }],
];
const WRITTEN = pieces(TEXT);
/** How much of the way is told when a state stands. */
const HOLD_AT: Record<string, number> = { asked: 0, loading: 1, thinking: 4, call: 5, step: 6, second: 7, writing: WAY.length + Math.floor(WRITTEN.length / 2) };
const STOPPED_AT = HOLD_AT.second;
const WRONG = "3.412,81";

let stopped = false;
let halt: (() => void) | null = null;
/** The questions asked in each chat with their answers, after the talk the stand-in keeps. */
export const playedIn: Record<number, unknown[]> = {};
type Reply = { message: number; chosen: number[]; other: string };
/** What was sent to a question back, by "<chat>:<message>". */
export const chosenIn: Record<string, { picked: number[]; other: string }> = {};

export function stopChat() {
  stopped = true;
  halt?.();
  return null;
}

/** Tells the script a thing at a time, and whether it ran to its end without being stopped. */
async function tell(script: Played[], wait: number): Promise<boolean> {
  for (const [event, payload] of script) {
    await new Promise((resolve) => setTimeout(resolve, wait));
    if (stopped) return false;
    emit(event, payload);
  }
  return true;
}

export async function askChat(args: Args) {
  stopped = false;
  halt = null;
  const play = new URLSearchParams(window.location.search).get("play");
  const asked = args?.asked as { chat?: number | null; question: string; reply?: Reply | null } | undefined;
  const reply = asked?.reply ?? null;
  if (reply && `${asked?.chat}:${reply.message}` in chosenIn) throw { kind: "refused", message: "Die Auswahl ist schon gesendet." };
  const wait = play ? PLAY_MS : SLOW_MS;
  const script = [...WAY, ...WRITTEN];
  if (play !== null && play in HOLD_AT) {
    if (!(await tell(script.slice(0, HOLD_AT[play]), wait))) return stop();
    return new Promise((_, reject) => (halt = () => reject(stopError())));
  }
  if (play === "stopped") {
    await tell(WAY.slice(0, STOPPED_AT), wait);
    return stop();
  }
  if (play === "failed") {
    await tell(WAY, wait);
    emit("chat-ended", { stopped: false });
    throw { kind: "refused", message: "Das Modell hat zweimal eine Abfrage geschrieben, die sich nicht lesen ließ." };
  }
  const replaced = play === "replaced";
  const told = replaced ? [...WAY, ...pieces(TEXT.replace("3.412,18", WRONG)), ["chat-again", { amounts: [WRONG + "€"] }] as Played, ...pieces(TEXT.replace("3.412,18", WRONG))] : script;
  if (!(await tell(told, wait))) return stop();
  emit("chat-ended", { stopped: false });
  const chat = asked?.chat ?? 1;
  if (reply) chosenIn[`${chat}:${reply.message}`] = { picked: reply.chosen, other: reply.other };
  return { chat, answer: playedAnswer(chat, reply ? replySentence(reply) : (asked?.question ?? ""), replaced, reply?.message ?? null) };
}

function stopError() {
  emit("chat-ended", { stopped: true });
  return { kind: "refused", message: "Die Frage wurde angehalten." };
}

function stop(): never {
  throw stopError();
}

/** The sentence a reply is kept as, with the place of a choice for its label. */
function replySentence(reply: Reply): string {
  const meant = reply.chosen.length > 0 ? `Gemeint: ${reply.chosen.map((at) => `Wahl ${at + 1}`).join(", ")}` : "";
  return [meant, reply.other].filter(Boolean).join(". ");
}

/** The question and its checked answer, kept after the talk of `chat`, with what replaced it where the check did. */
function playedAnswer(chat: number, question: string, replaced: boolean, replyTo: number | null) {
  const id = 100 + (playedIn[chat]?.length ?? 0);
  const text = replaced ? "Die Zahlen dazu kann ich nicht sicher wiedergeben. Die Quellen stehen unten." : TEXT;
  const answer = {
    id: id + 1,
    role: "archive",
    text,
    parts: [{ kind: "text", text }],
    choices: [],
    sources: [{ document: null, booking: 2, label: "Supermarkt Nord · 28.10.2026" }],
    askedAt: new Date().toISOString(),
    steps: [CATEGORY_STEP, MONTHS_STEP],
    proofs: replaced ? [] : ["3.412,18€", "498,30€", "271,05€"].map((amount, at) => ({ amount, step: at === 0 ? 0 : 1, sources: at === 0 ? [0] : [] })),
    checked: replaced ? 0 : 3,
    breakdowns: 0,
    thinking: "",
    model: "gemma4:12b-it-qat",
    inPlaceOf: null,
    way: { ms: 6400, loadedMs: 1300, corrected: replaced ? [WRONG + "€"] : [], replaced: replaced ? [WRONG + "€"] : [], depth: "brief" },
  };
  const asking = { ...answer, id, role: "owner", replyTo, text: question, parts: [{ kind: "text", text: question }], sources: [], steps: [], proofs: [], checked: 0, model: "", way: { ms: 0, loadedMs: null, corrected: [], replaced: [], depth: null } };
  playedIn[chat] = [...(playedIn[chat] ?? []), asking, answer];
  return answer;
}
