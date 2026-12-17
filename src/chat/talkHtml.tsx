// A seam for the tests of the talk: `talkOf` drawn as static markup with nothing to click and nothing running.
import { renderToStaticMarkup } from "react-dom/server";
import { type TalkOf, talkOf } from "./Chat";
import { panesOf } from "./panes";

export const nothing = () => undefined;

export function talkHtml(of: Partial<TalkOf>): string {
  return renderToStaticMarkup(
    talkOf({
      messages: [],
      chosen: 2,
      starters: [],
      live: null,
      ask: { question: "", setQuestion: nothing, pending: null, pendingIn: null, askText: async () => undefined, askReply: async () => null, stop: nothing, fresh: null },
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
