// A small stack of sheets with the stamp of what is done: the end of Prüfen, and Start on a day where nothing waits.
import { Stamp } from "./Stamp";
import { cn } from "./motion";

const LINES_ON_SHEET = ["58%", "82%", "74%", "88%", "46%"];

export function StampedSheets({ small = false }: { small?: boolean }) {
  return (
    <span aria-hidden className={cn("relative block shrink-0", small ? "h-32 w-25" : "h-64 w-50")}>
      <span className={cn("absolute top-0 left-0 block h-64 w-50 origin-top-left", small && "scale-50")}>
        <span className="absolute inset-0 -rotate-6 rounded-[4px] bg-paper opacity-60 shadow-raised" />
        <span className="absolute inset-0 rotate-3 rounded-[4px] bg-paper opacity-80 shadow-raised" />
        <span className="absolute inset-0 flex flex-col gap-3 rounded-[4px] bg-paper px-5 pt-7 shadow-raised">
          {LINES_ON_SHEET.map((width, at) => (
            <span key={at} className="h-1.5 rounded-full bg-paper-line" style={{ width }} />
          ))}
        </span>
        <Stamp kind={small ? "done" : "checked"} className="absolute right-3 bottom-9 [animation-delay:var(--duration-move)]" />
      </span>
    </span>
  );
}
