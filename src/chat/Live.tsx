// A question while the model works on it: the question, its way so far and the text as the model writes it, every
// amount in a dashed frame until the check ran (knowledge/decision-views.md, "The way to an answer"). The caret after
// Beautiful UI "Streaming Text" (MIT, adapted). Stopped or failed, the way stays with "Erneut fragen".
import { useEffect, useState } from "react";
import { Button, type Step } from "../ui";
import { Question, type Jumps } from "./Answer";
import { Way } from "./Way";
import { type Live, withAmounts, wayOfLive } from "./wayLines";

/** How often the running times are drawn anew, in ms. */
const TICK_MS = 100;

type LiveProps = Pick<Jumps, "onOpenBooking" | "onOpenDocument" | "onBookings"> & { live: Live; step: Step; onAgain: () => void };

export function LiveAnswer({ live, step, onAgain, ...jumps }: LiveProps) {
  const now = useNow(live.end === null);
  return (
    <>
      {live.question && <Question text={live.question} />}
      <div className="flex min-w-0 flex-col gap-2">
        <Way lines={wayOfLive(live, now)} step={step} live {...jumps} />
        {live.text && !live.end && growing(live.text)}
        {live.end && (
          <Button size="small" className="self-start" onClick={onAgain}>
            {live.end.kind === "stopped" ? "Erneut fragen" : "Erneut versuchen"}
          </Button>
        )}
      </div>
    </>
  );
}

/** The text as the model writes it: not read aloud while it grows, its amounts muted in a dashed frame, "Ungeprüft" under it. */
function growing(text: string) {
  return (
    <>
      <p aria-busy className="whitespace-pre-wrap">
        {withAmounts(text).map((piece, at) =>
          piece.amount ? (
            <span key={at} className="rounded-[4px] px-0.5 text-fg-muted tabular-nums outline-1 -outline-offset-1 outline-line-strong outline-dashed">
              {piece.text}
            </span>
          ) : (
            <span key={at}>{piece.text}</span>
          ),
        )}
        <span aria-hidden className="ml-px inline-block h-[1.1em] w-px translate-y-[0.2em] bg-fg" />
      </p>
      <span className="inline-flex items-center gap-1.5 self-end text-small text-fg-muted">
        <span className="block size-2 rounded-full shadow-[inset_0_0_0_1.5px_var(--fg-muted)]" />
        Ungeprüft
      </span>
    </>
  );
}

/** The moment now, drawn anew while `running`, so only the question that runs draws itself again. */
function useNow(running: boolean): number {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    if (!running) return;
    const timer = window.setInterval(() => setNow(Date.now()), TICK_MS);
    return () => window.clearInterval(timer);
  }, [running]);
  return now;
}
