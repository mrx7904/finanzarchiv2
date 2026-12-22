// The stamp of Prüfen: what the owner decided lands on the page as an office stamps a paper, with the owner's day. The
// ink is the color of the state, green for what was checked, red for what went. It is uneven as ink on paper is, by a
// mask of noise (stamp-ink.png, made for this app); an SVG filter that makes the noise itself cost a third of a second.
// Drawn for this app. Its landing is CSS on the duration tokens, so under reduced motion it stands there at once.
import { localDay } from "./day";
import { cn } from "./motion";

export type StampKind = "checked" | "deleted" | "done";

const STAMPS: Record<StampKind, { word: string; ink: string }> = {
  checked: { word: "GEPRÜFT", ink: "text-stamp-ok" },
  done: { word: "ERLEDIGT", ink: "text-stamp-ok" },
  deleted: { word: "GELÖSCHT", ink: "text-stamp-danger" },
};

const MONTHS = ["JAN.", "FEB.", "MÄRZ", "APR.", "MAI", "JUNI", "JULI", "AUG.", "SEPT.", "OKT.", "NOV.", "DEZ."];

/** "22. DEZ. 2026", as the wheels of a date stamp show it. */
export function stampDay(iso: string): string {
  const [year, month, day] = iso.split("-").map(Number);
  return `${day}. ${MONTHS[(month ?? 1) - 1] ?? ""} ${year}`;
}

export function Stamp({ kind, day = localDay(new Date()), className }: { kind: StampKind; day?: string; className?: string }) {
  const { word, ink } = STAMPS[kind];
  return (
    <span aria-hidden data-stamp={kind} className={cn("fa-stamp pointer-events-none inline-flex flex-col items-center rounded-[10px] border-[3px] border-current px-[3px] py-[3px] leading-none select-none", ink, className)}>
      <span className="flex flex-col items-center gap-1 rounded-[5px] border-[1.5px] border-current px-3.5 pt-2 pb-1.5 font-stamp">
        <span className="text-[34px] tracking-[0.06em]">{word}</span>
        <span className="text-[15px] tracking-[0.12em] tabular-nums">{stampDay(day)}</span>
      </span>
    </span>
  );
}
