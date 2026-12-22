// The page of a question as the top sheet of a stack: the sheets still waiting lie under it. An answer stamps the sheet
// and files it away while the next one already lies there, so nobody waits for the motion; a question skipped is only
// put aside. After the idea of an in tray, drawn for this app.
import type { ReactNode } from "react";
import { AnimatePresence, Stamp, cn, m, spring, useIsPresent, usePresenceData, type StampKind } from "../ui";

/** The sheets seen under the top one, however many wait. */
const SHEETS_SEEN = 2;
/** How long the stamp is read before its sheet goes, in seconds. */
const STAMP_READ = 0.42;

const sheet = {
  waiting: { opacity: 0, y: 10, scale: 0.985 },
  top: { opacity: 1, y: 0, scale: 1 },
  gone: (stamp: StampKind | null) =>
    stamp
      ? { opacity: 0, x: -72, rotate: -2.5, zIndex: 1, pointerEvents: "none" as const, transition: { ...spring, delay: STAMP_READ, zIndex: { duration: 0 }, pointerEvents: { duration: 0 } } }
      : { opacity: 0, x: -24, zIndex: 1, pointerEvents: "none" as const, transition: { ...spring, zIndex: { duration: 0 }, pointerEvents: { duration: 0 } } },
};

type PageStackProps = {
  /** The question whose page lies on top. */
  question: string;
  /** How many wait after it. */
  waiting: number;
  /** What the last answer stamped, null when the question was left without one. */
  stamp: StampKind | null;
  children: ReactNode;
};

export function PageStack({ question, waiting, stamp, children }: PageStackProps) {
  return (
    <div className="relative min-h-0 min-w-0">
      {Array.from({ length: SHEETS_SEEN }, (_, under) => (
        <span
          key={under}
          aria-hidden
          className={cn("absolute rounded-panel bg-surface shadow-panel transition-[opacity,translate] duration-(--duration-move) ease-(--ease-out)", waiting > under ? "opacity-100" : "-translate-y-2 opacity-0")}
          style={{ insetInline: 10 * (under + 1), top: 40, bottom: -6 * (under + 1), zIndex: -under - 1 }}
        />
      ))}
      <AnimatePresence initial={false} custom={stamp}>
        <m.div key={question} custom={stamp} variants={sheet} initial="waiting" animate="top" exit="gone" transition={spring} className="absolute inset-0 flex min-h-0 flex-col rounded-panel bg-surface p-3 shadow-panel">
          {children}
          <StampOfTheGone />
        </m.div>
      </AnimatePresence>
    </div>
  );
}

/** The stamp on a sheet that goes. A sheet on its way out keeps what it showed, so it asks the stack what it was given. */
function StampOfTheGone() {
  const present = useIsPresent();
  const stamp = usePresenceData() as StampKind | null | undefined;
  if (present || !stamp) return null;
  return <Stamp kind={stamp} className="absolute right-[14%] bottom-[22%]" />;
}
