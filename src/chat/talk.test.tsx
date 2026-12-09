import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import type { ChatMessageRow } from "../bindings";
import { type TalkOf, talkOf } from "./Chat";
import { panesOf } from "./panes";
import { messagesOf } from "./useChat";

const nothing = () => undefined;
const question: ChatMessageRow = { id: 7, role: "owner", text: "Wohin ging die Miete?", sources: [], askedAt: "2026-02-01T10:00:00Z", steps: [], proofs: [], checked: 0, breakdowns: 0, thinking: "" };

const talk = (of: Partial<TalkOf>) =>
  renderToStaticMarkup(
    talkOf({
      messages: [],
      chosen: 2,
      starters: ["Was kostet die Miete?"],
      liveSteps: [],
      ask: { question: "", setQuestion: nothing, pending: null, pendingIn: null, askText: async () => undefined },
      error: null,
      onRetry: nothing,
      modelMissing: null,
      talkEnd: { current: null },
      range: "",
      setRange: nothing,
      years: [],
      open: null,
      panes: panesOf("M"),
      onBreakdown: nothing,
      onOpenDocument: nothing,
      onOpenBooking: nothing,
      onBookings: nothing,
      ...of,
    }),
  );

describe("the talk of a chat", () => {
  it("shows a talk only under the chat it was loaded for", () => {
    const loaded = { chat: 1, rows: [question] };
    expect(messagesOf(loaded, 2)).toBeNull();
    expect(messagesOf(loaded, 1)).toEqual([question]);
    expect(messagesOf(loaded, null)).toEqual([]);
    expect(messagesOf(null, 1)).toBeNull();
  });

  it("says that a talk could not be loaded with Erneut versuchen, and nothing else stands in it", () => {
    const html = talk({ messages: null, error: "Der Chat ließ sich nicht laden." });
    expect(html).toContain("Der Chat ließ sich nicht laden.");
    expect(html).toContain("Erneut versuchen");
    expect(html).not.toContain("Was möchtest du über dein Archiv wissen?");
    expect(html).not.toContain("Was kostet die Miete?");
  });

  it("puts back no Erneut versuchen under a talk that stands, where a question was refused", () => {
    const html = talk({ messages: [question], error: "Das Modell antwortet nicht." });
    expect(html).toContain("Wohin ging die Miete?");
    expect(html).toContain("Das Modell antwortet nicht.");
    expect(html).not.toContain("Erneut versuchen");
  });
});
