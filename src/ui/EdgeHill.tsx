// The handle that folds a column away (#119): a hill growing out of the column's edge line, asked for by the owner on
// 2026-12-01 ("wie so ein hügel aufbauen, kein kreis"). Its shoulders leave the line tangentially and it is filled
// with the column's own color, so it reads as the column bulging out, not as a button laid on top. None of the six UI
// sources has such a handle, it is drawn here (knowledge/decision-ui-libraries.md).
import { Icon } from "./icons";
import { cn } from "./motion";

const HILL = "M0 0C0 18 14 22 14 36S0 54 0 72";

type EdgeHillProps = {
  /** Which way the hill grows out of its edge. */
  grows: "left" | "right";
  /** Which way its chevron points: where the column goes. */
  points: "left" | "right";
  /** The color of the column it grows out of, a CSS value. */
  fill: string;
  label: string;
  title: string;
  onClick: () => void;
  /** Its place and when it shows; out of sight by default, shown on its own hover and focus. */
  className?: string;
};

export function EdgeHill({ grows, points, fill, label, title, onClick, className }: EdgeHillProps) {
  return (
    <button
      type="button"
      aria-label={label}
      title={title}
      onClick={onClick}
      className={cn(
        "absolute top-1/2 z-10 flex h-18 w-[15px] -translate-y-1/2 items-center justify-center text-fg-muted opacity-0 transition-quick hover:text-fg hover:opacity-100 focus-visible:opacity-100",
        className,
      )}
    >
      <svg aria-hidden width="15" height="72" viewBox="0 0 15 72" className={cn("absolute inset-0 overflow-visible", grows === "left" && "-scale-x-100")}>
        <path d={HILL} fill={fill} />
        <path d={HILL} fill="none" stroke="var(--line)" strokeWidth="1" transform="translate(0.5 0)" />
      </svg>
      <Icon name="chevronRight" size={12} className={cn("relative", points === "left" && "rotate-180")} />
    </button>
  );
}
