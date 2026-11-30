import { useLayoutEffect, useRef, useState } from "react";
import { Button, cn } from "../ui";
import { type Card, type Line, chain, columns, folded, lineWords } from "./layout";

// The picture "Zusammenhang" (#73) in the two variants the owner picks from (knowledge/decision-views.md): A "Kette",
// each thing under the one it was reached from with its line in the gutter, and B "Spalten", documents, bookings and the
// rest side by side with drawn lines. Both are drawn from the core's cards and lines only, fixed in width, never
// scrolling sideways, every card and line reached by the keyboard. Lines are plain SVG of the design system: no package.

export type PictureProps = {
  cards: Card[];
  lines: Line[];
  onOpen: (card: Card) => void;
  onUndo?: (line: Line) => void;
};

function CardBox({ card, first, onOpen, refFor }: { card: Card; first?: boolean; onOpen: (card: Card) => void; refFor?: (element: HTMLButtonElement | null) => void }) {
  return (
    <button
      ref={refFor}
      type="button"
      onClick={() => onOpen(card)}
      className={cn("flex w-full min-w-0 flex-col rounded-control bg-surface px-3 py-2 text-left shadow-panel transition-quick hover:bg-hover", first && "shadow-[inset_0_0_0_1.5px_var(--fg)]")}
    >
      <span className="text-small text-fg-muted">{card.kind}</span>
      <span className="truncate font-medium">{card.name}</span>
      {(card.day || card.amount) && (
        <span className="flex justify-between gap-2 text-small text-fg-muted tabular-nums">
          <span>{card.day ? card.day.split("-").reverse().join(".") : ""}</span>
          <span className="text-fg">{card.amount ?? ""}</span>
        </span>
      )}
    </button>
  );
}

function Why({ line, onUndo }: { line: Line; onUndo?: (line: Line) => void }) {
  const [open, setOpen] = useState(false);
  const undoable = line.undoLink !== null || line.undoMove !== null;
  return (
    <span className="flex flex-wrap items-center gap-1">
      <Button size="small" kind="plain" aria-expanded={open} onClick={() => setOpen(!open)}>
        Warum?
      </Button>
      {undoable && onUndo && (
        <Button size="small" kind="plain" onClick={() => onUndo(line)}>
          Rückgängig
        </Button>
      )}
      {open && <span className="basis-full text-small text-fg-muted">{line.why}</span>}
    </span>
  );
}

/** Variant A, "Kette". */
export function ChainPicture({ cards, lines, onOpen, onUndo }: PictureProps) {
  const [all, setAll] = useState(false);
  if (cards.length <= 1) return <p className="text-small text-fg-muted">Nichts verknüpft</p>;
  const { shown, more } = folded(chain(cards, lines), all);
  return (
    <div className="flex flex-col gap-1">
      <ol aria-label="Zusammenhang" className="flex flex-col">
        {shown.map(({ card, depth, line }) => (
          <li key={card.key} style={{ paddingLeft: `${Math.min(depth, 4) * 28}px` }} className="relative py-1">
            {depth > 0 && (
              <span aria-hidden className="absolute top-0 bottom-1/2 border-l-[1.5px] border-b-[1.5px] border-line-strong rounded-bl-[6px]" style={{ left: `${(Math.min(depth, 4) - 1) * 28 + 12}px`, width: "14px" }} />
            )}
            <div className="flex max-w-md flex-col gap-0.5">
              <CardBox card={card} first={depth === 0} onOpen={onOpen} />
              {line && (
                <span aria-label={lineWords(line, cards)}>
                  <Why line={line} onUndo={onUndo} />
                </span>
              )}
            </div>
          </li>
        ))}
      </ol>
      {more > 0 && (
        <Button size="small" kind="plain" onClick={() => setAll(true)}>
          und {more} weitere
        </Button>
      )}
    </div>
  );
}

/** Variant B, "Spalten". */
export function ColumnsPicture({ cards, lines, onOpen, onUndo }: PictureProps) {
  const [all, setAll] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const places = useRef(new Map<string, HTMLButtonElement>());
  const [paths, setPaths] = useState<{ key: string; d: string; near: boolean }[]>([]);
  const [chosen, setChosen] = useState<string | null>(cards[0]?.key ?? null);
  const groups = columns(cards).map((column) => ({ ...column, ...folded(column.cards, all) }));
  const more = groups.reduce((sum, group) => sum + group.more, 0);
  const shownKeys = new Set(groups.flatMap((group) => group.shown.map((card) => card.key)));

  useLayoutEffect(() => {
    const element = box.current;
    if (!element) return;
    const draw = () => {
      const frame = element.getBoundingClientRect();
      const at = (key: string) => {
        const rect = places.current.get(key)?.getBoundingClientRect();
        return rect ? { left: rect.left - frame.left, right: rect.right - frame.left, middle: rect.top - frame.top + rect.height / 2 } : null;
      };
      setPaths(
        lines.flatMap((line, index) => {
          const a = at(line.from);
          const b = at(line.to);
          if (!a || !b) return [];
          const [left, right] = a.left <= b.left ? [a, b] : [b, a];
          const near = line.from === chosen || line.to === chosen;
          if (Math.abs(left.left - right.left) < 4) {
            // Two cards of one column: a bow at their left.
            const x = left.left;
            return [{ key: `${index}`, d: `M ${x} ${left.middle} C ${x - 22} ${left.middle}, ${x - 22} ${right.middle}, ${x} ${right.middle}`, near }];
          }
          const mid = (left.right + right.left) / 2;
          return [{ key: `${index}`, d: `M ${left.right} ${left.middle} C ${mid} ${left.middle}, ${mid} ${right.middle}, ${right.left} ${right.middle}`, near }];
        }),
      );
    };
    draw();
    const observer = new ResizeObserver(draw);
    observer.observe(element);
    return () => observer.disconnect();
  }, [lines, all, chosen, cards]);

  if (cards.length <= 1) return <p className="text-small text-fg-muted">Nichts verknüpft</p>;
  const own = lines.filter((line) => (line.from === chosen || line.to === chosen) && shownKeys.has(line.from) && shownKeys.has(line.to));
  return (
    <div className="flex flex-col gap-3">
      <div ref={box} className="relative grid gap-x-12 gap-y-2 px-6" style={{ gridTemplateColumns: `repeat(${groups.length}, minmax(0, 1fr))` }}>
        <svg aria-hidden className="pointer-events-none absolute inset-0 h-full w-full overflow-visible">
          {paths.map((path) => (
            <path key={path.key} d={path.d} fill="none" stroke={path.near ? "var(--fg)" : "var(--line-strong)"} strokeWidth={path.near ? 1.5 : 1} />
          ))}
        </svg>
        {groups.map((group) => (
          <section key={group.title} aria-label={group.title} className="relative flex min-w-0 flex-col gap-2">
            <span className="text-small font-medium text-fg-muted">{group.title}</span>
            {group.shown.map((card) => (
              <div key={card.key} onFocusCapture={() => setChosen(card.key)} onMouseEnter={() => setChosen(card.key)}>
                <CardBox
                  card={card}
                  first={card.key === cards[0]?.key}
                  onOpen={onOpen}
                  refFor={(element) => {
                    if (element) places.current.set(card.key, element);
                    else places.current.delete(card.key);
                  }}
                />
              </div>
            ))}
          </section>
        ))}
      </div>
      {more > 0 && (
        <Button size="small" kind="plain" onClick={() => setAll(true)}>
          und {more} weitere
        </Button>
      )}
      <ul aria-label="Verbindungen" className="flex flex-col gap-1 border-t border-line pt-2">
        {own.map((line) => (
          <li key={`${line.from}-${line.to}`} className="flex flex-wrap items-center justify-between gap-2 text-small">
            <span className="truncate">{lineWords(line, cards)}</span>
            <Why line={line} onUndo={onUndo} />
          </li>
        ))}
      </ul>
    </div>
  );
}
