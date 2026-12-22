import { useEffect, useState } from "react";
import { events } from "../bindings";
import { Icon } from "../ui";

// "Hier ablegen" while files are dragged over the window, and one line after the drop with how many the intake took.
// The core hears the drag (`lib.rs`), the window only draws. The mark covers nothing a click could need: it lets every
// pointer through and is gone when the files leave or land.

/** How long the line after a drop stands. */
const DROPPED_LINE_MS = 4000;

/** Files over the window, and what the last drop took, for as long as its line stands. */
export function useDrop(initial = false) {
  const [over, setOver] = useState(initial);
  const [taken, setTaken] = useState<number | null>(null);
  useEffect(() => {
    let timer: ReturnType<typeof setTimeout> | null = null;
    const hover = events.dropHover.listen((event) => setOver(event.payload.over));
    const dropped = events.dropped.listen((event) => {
      setTaken(event.payload.files);
      if (timer !== null) clearTimeout(timer);
      timer = setTimeout(() => setTaken(null), DROPPED_LINE_MS);
    });
    return () => {
      if (timer !== null) clearTimeout(timer);
      void hover.then((unlisten) => unlisten());
      void dropped.then((unlisten) => unlisten());
    };
  }, []);
  return { over, taken };
}

/** "3 Dateien in den Eingang", "Keine Datei übernommen" when the drop held none the archive takes. */
export function droppedLine(files: number): string {
  if (files === 0) return "Keine Datei übernommen";
  return files === 1 ? "1 Datei in den Eingang" : `${files.toLocaleString("de-DE")} Dateien in den Eingang`;
}

export function DropMark({ over, taken }: { over: boolean; taken: number | null }) {
  return (
    <>
      {over && (
        <div aria-hidden className="fa-drop pointer-events-none fixed inset-3 z-50 flex items-center justify-center rounded-panel border-2 border-dashed border-line-strong bg-canvas/70">
          <span className="rounded-panel bg-surface px-5 py-3 text-heading font-semibold shadow-panel">Hier ablegen</span>
        </div>
      )}
      {taken !== null && !over && (
        <div role="status" className="fa-drop pointer-events-none fixed inset-x-0 bottom-6 z-50 mx-auto flex w-fit items-center gap-2 rounded-panel bg-raised px-4 py-2 text-small shadow-raised">
          {taken > 0 && <Icon name="check" size={14} className="text-ok" />}
          {droppedLine(taken)}
        </div>
      )}
    </>
  );
}
