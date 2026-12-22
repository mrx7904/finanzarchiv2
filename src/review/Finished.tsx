// Prüfen when the owner answered the last question: the sheet with its stamp, and how much was done. It stands only
// after answers of this visit; an archive that had nothing to ask says "Nichts zu prüfen" as before.
import { useEffect } from "react";
import { RollingFigure, StampedSheets, playFinished } from "../ui";
import { finishedLine } from "./keys";

export function Finished({ answered, minutes, filed }: { answered: number; minutes: number; filed: string }) {
  useEffect(playFinished, []);
  return (
    <div data-empty className="flex flex-col items-center gap-7 px-6 py-8 text-center">
      <StampedSheets />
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
