// Prüfen when the owner answered the last question: the sheet with its stamp, and how much was done. It stands only
// after answers of this visit; an archive that had nothing to ask says "Nichts zu prüfen" as before.
import { useEffect } from "react";
import { RollingFigure, Stamp, playFinished } from "../ui";
import { finishedLine } from "./keys";

const LINES_ON_SHEET = ["58%", "82%", "74%", "88%", "46%"];

export function Finished({ answered, minutes, filed }: { answered: number; minutes: number; filed: string }) {
  useEffect(playFinished, []);
  return (
    <div data-empty className="flex flex-col items-center gap-7 px-6 py-8 text-center">
      <span aria-hidden className="relative block h-64 w-50">
        <span className="absolute inset-0 -rotate-6 rounded-[4px] bg-paper opacity-60 shadow-raised" />
        <span className="absolute inset-0 rotate-3 rounded-[4px] bg-paper opacity-80 shadow-raised" />
        <span className="absolute inset-0 flex flex-col gap-3 rounded-[4px] bg-paper px-5 pt-7 shadow-raised">
          {LINES_ON_SHEET.map((width, at) => (
            <span key={at} className="h-1.5 rounded-full bg-paper-line" style={{ width }} />
          ))}
        </span>
        <Stamp kind="checked" className="absolute right-3 bottom-9 [animation-delay:var(--duration-move)]" />
      </span>
      <div className="flex flex-col gap-1">
        <p className="text-[24px] leading-tight font-semibold tracking-tight">Alles geprüft</p>
        <p className="text-fg-muted">
          <RollingFigure value={finishedLine(answered, minutes)} />
          {filed && (
            <>
              <br />
              {filed}
            </>
          )}
        </p>
      </div>
    </div>
  );
}
