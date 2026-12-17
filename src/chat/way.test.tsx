import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import type { ChatMessageRow, ChatStep } from "../bindings";
import { type TalkOf, talkOf } from "./Chat";
import { panesOf } from "./panes";
import { type Live, type Told, type WayLine, announced, asked, heard, wayOfAnswer, wayOfLive } from "./wayLines";

const nothing = () => undefined;
const rows = [
  { day: "28.10.2026", label: "Supermarkt Nord", category: "Lebensmittel", account: "Girokonto", amount: "-64,12 €", share: null, booking: 11, document: null },
  { day: "24.10.2026", label: "Bäckerei Korn", category: "Lebensmittel", account: "Girokonto", amount: "-8,40 €", share: null, booking: 12, document: null },
];
const category: ChatStep = { tool: "Kategorie", asked: "Lebensmittel, 2026", chips: ["Lebensmittel", "2026"], found: "87 Buchungen", ms: 100, modelMs: 1600, thinking: "Ich frage die Kategorie ab.", rows, count: 87, bookings: [11, 12] };
const months: ChatStep = { tool: "Einnahmen und Ausgaben", asked: "2026", chips: ["2026"], found: "10 Monate", ms: 100, modelMs: 500, thinking: "", rows: [], count: 10, bookings: [] };

/** A question played through the states of #203 up to `until` told things, one second apart. */
function played(tolds: Told[]): Live {
  return tolds.reduce((live, told, at) => heard(live, told, 1000 * (at + 1)), asked("Wie viel für Lebensmittel?", 2, 0));
}

const THROUGH: Told[] = [
  { kind: "loading" },
  { kind: "loaded", ms: 1300 },
  { kind: "thinking", text: "Ich frage die Kategorie ab." },
  { kind: "call", tool: "Kategorie", chips: ["Lebensmittel", "2026"] },
  { kind: "step", step: category },
  { kind: "call", tool: "Einnahmen und Ausgaben", chips: ["2026"] },
  { kind: "step", step: months },
  { kind: "writing", text: "Es waren 3.412,18 €" },
];

const kinds = (lines: WayLine[]) => lines.map((line) => (line.kind === "step" ? `step:${line.step.tool}` : line.kind === "loading" || line.kind === "thought" ? `${line.kind}${line.running ? "…" : ""}` : line.kind));

describe("the way while the model works", () => {
  it("draws each state of the draft in its order", () => {
    const at = (count: number) => kinds(wayOfLive(played(THROUGH.slice(0, count)), 1000 * count + 500));
    expect(at(0)).toEqual(["asked"]);
    expect(at(1)).toEqual(["loading…"]);
    expect(at(2)).toEqual(["loading", "pondering"]);
    expect(at(3)).toEqual(["loading", "thought…"]);
    expect(at(4)).toEqual(["loading", "thought", "call"]);
    expect(at(5)).toEqual(["loading", "thought", "step:Kategorie", "pondering"]);
    expect(at(7)).toEqual(["loading", "thought", "step:Kategorie", "step:Einnahmen und Ausgaben", "pondering"]);
    expect(at(8)).toEqual(["loading", "thought", "step:Kategorie", "step:Einnahmen und Ausgaben", "writing"]);
  });

  it("keeps the steps of a stopped question, shows it stopped and writes no answer", () => {
    const live = played([...THROUGH.slice(0, 6), { kind: "stopped" }]);
    const lines = wayOfLive(live, 99_000);
    expect(kinds(lines)).toEqual(["loading", "thought", "step:Kategorie", "call", "stopped"]);
    expect(lines.find((line) => line.kind === "call")).toMatchObject({ halted: true });
    const html = talk({ live, messages: [] });
    expect(html).toContain("Gestoppt");
    expect(html).toContain("Erneut fragen");
    expect(html).not.toContain("Ungeprüft");
  });

  it("keeps both steps of a failure after two steps and says the failure where the answer would stand", () => {
    const live = played([...THROUGH.slice(0, 7), { kind: "failed", failure: "Das Modell hat zweimal eine Abfrage geschrieben, die sich nicht lesen ließ." }]);
    expect(kinds(wayOfLive(live, 99_000))).toEqual(["loading", "thought", "step:Kategorie", "step:Einnahmen und Ausgaben", "failed"]);
    const html = talk({ live, messages: [] });
    expect(html).toContain("die sich nicht lesen ließ.");
    expect(html).toContain("Erneut versuchen");
  });

  it("drops the text the model wrote when it is asked to write again, and names the amounts", () => {
    const live = played([...THROUGH, { kind: "again", amounts: ["3.412,18€"] }]);
    expect(live.text).toBe("");
    expect(kinds(wayOfLive(live, 99_000)).at(-2)).toBe("corrected");
  });

  it("hears nothing after its end", () => {
    const live = played([{ kind: "stopped" }, { kind: "writing", text: "zu spät" }]);
    expect(live.text).toBe("");
  });

  it("is announced once per step and at its end, never by its growing text", () => {
    expect(announced(played(THROUGH.slice(0, 5)), null)).toBe("Kategorie Lebensmittel 2026 fertig");
    expect(announced(played(THROUGH), null)).toBe("Einnahmen und Ausgaben 2026 fertig");
    expect(announced(played([{ kind: "stopped" }]), null)).toBe("Gestoppt");
    expect(announced(null, { checked: 3 })).toBe("Antwort fertig, 3 Beträge geprüft");
  });
});

const kept = (of: Partial<ChatMessageRow>): ChatMessageRow => ({
  id: 8,
  role: "archive",
  text: "Es waren 3.412,18 €.",
  parts: [{ kind: "text", text: "Es waren 3.412,18 €." }],
  sources: [],
  askedAt: "2026-10-31T10:00:00Z",
  steps: [category, months],
  proofs: [{ amount: "3.412,18€", step: 0, sources: [] }],
  checked: 1,
  breakdowns: 0,
  thinking: "",
  choices: [],
  model: "gemma4:12b-it-qat",
  inPlaceOf: null,
  way: { ms: 6400, loadedMs: 1300, corrected: [], replaced: [], depth: null },
  ...of,
});

describe("the way of an answer opened again", () => {
  it("shows the same lines in the same order as it did live", () => {
    const live = played(THROUGH.slice(0, 7));
    const done = wayOfLive(live, 99_000).filter((line) => line.kind !== "pondering");
    expect(wayOfAnswer(kept({}))).toEqual(done);
  });

  it("shows of an answer kept before the way was kept only the steps it has", () => {
    const old = kept({ steps: [{ ...months, chips: [], rows: [], thinking: "" }], way: { ms: 0, loadedMs: null, corrected: [], replaced: [], depth: null } });
    expect(kinds(wayOfAnswer(old))).toEqual(["step:Einnahmen und Ausgaben"]);
  });

  it("folds to one line with its steps and its time at S and stays open at L", () => {
    const question = { ...kept({}), id: 7, role: "owner" as const, steps: [], proofs: [], checked: 0, model: "" };
    const folded = talk({ messages: [question, kept({})], step: "S", panes: panesOf("S") });
    expect(folded).toContain("2 Schritte · 6,4 s · gemma4:12b-it-qat");
    expect(folded).not.toContain("Supermarkt Nord");
    const open = talk({ messages: [question, kept({})], step: "L", panes: panesOf("L") });
    expect(open).toContain("Supermarkt Nord");
    expect(open).toContain("Alle 87 in „Umsätze“");
  });

  it("names a depth other than brief in the folded way", () => {
    const question = { ...kept({}), id: 7, role: "owner" as const, steps: [], proofs: [], checked: 0, model: "" };
    const at = (depth: "brief" | "detailed" | "thorough") => talk({ messages: [question, kept({ way: { ...kept({}).way, depth } })], step: "S", panes: panesOf("S") });
    expect(at("detailed")).toContain("2 Schritte · 6,4 s · ausführlich · gemma4:12b-it-qat");
    expect(at("thorough")).toContain("2 Schritte · 6,4 s · gründlich · gemma4:12b-it-qat");
    expect(at("brief")).toContain("2 Schritte · 6,4 s · gemma4:12b-it-qat");
  });
});

describe("an amount", () => {
  it("is framed as unchecked while the answer grows and bold with its check only after the end", () => {
    const growing = talk({ live: played(THROUGH), messages: [] });
    expect(growing).toContain("Ungeprüft");
    expect(growing).toMatch(/outline-dashed[^>]*>3\.412,18 €</);
    expect(growing).not.toContain("<strong");
    const question = { ...kept({}), id: 7, role: "owner" as const, steps: [], proofs: [], checked: 0 };
    const checked = talk({ messages: [question, kept({})] });
    expect(checked).toMatch(/<strong[^>]*>3\.412,18 €<\/strong>/);
    expect(checked).not.toContain("Ungeprüft");
  });
});

describe("a chat switched while its question runs", () => {
  it("shows the way only in the chat it was asked in, and again when the owner comes back", () => {
    const live = played(THROUGH.slice(0, 5));
    expect(talk({ live, chosen: 1, messages: [] })).not.toContain("Kategorie");
    expect(talk({ live, chosen: 2, messages: [] })).toContain("Kategorie");
  });
});

function talk(of: Partial<TalkOf>) {
  return renderToStaticMarkup(
    talkOf({
      messages: [],
      chosen: 2,
      starters: [],
      live: null,
      ask: { question: "", setQuestion: nothing, pending: null, pendingIn: null, askText: async () => undefined, stop: nothing, fresh: null },
      error: null,
      onRetry: nothing,
      modelMissing: null,
      scroller: nothing,
      range: "",
      setRange: nothing,
      depth: "fitting",
      setDepth: nothing,
      years: [],
      open: null,
      panes: panesOf("M"),
      step: "M",
      onBreakdown: nothing,
      onOpenDocument: nothing,
      onOpenBooking: nothing,
      onBookings: nothing,
      ...of,
    }),
  );
}
