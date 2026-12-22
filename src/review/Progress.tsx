// How far the owner is in the questions of a group: one mark per question that fills as it is answered, and one bar where
// they are too many to be counted by eye.
import { cn } from "../ui";

/** More questions than this are one bar. */
const MOST_MARKS = 24;

export function Progress({ answered, total, className }: { answered: number; total: number; className?: string }) {
  if (total === 0) return null;
  const marks = total <= MOST_MARKS ? Array.from({ length: total }, (_, at) => (at < answered ? 1 : 0)) : [answered / total];
  return (
    <div role="progressbar" aria-label="Beantwortete Fragen" aria-valuemin={0} aria-valuemax={total} aria-valuenow={answered} className={cn("flex w-full shrink-0 gap-1", className)}>
      {marks.map((share, at) => (
        <span key={at} className="h-1 min-w-0 flex-1 overflow-hidden rounded-full bg-line">
          <span className="block h-full origin-left rounded-full bg-accent transition-[scale] duration-(--duration-move) ease-(--ease-out)" style={{ scale: `${share} 1` }} />
        </span>
      ))}
    </div>
  );
}
