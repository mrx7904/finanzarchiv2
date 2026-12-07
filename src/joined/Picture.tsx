// The picture "Zusammenhang", the variant "Spalten" of knowledge/decision-views.md: documents, bookings and the rest
// side by side with drawn lines, the lines of the card under the pointer or the focus in the ink, its joins listed
// under the picture. Drawn from the core's cards and lines only, fixed in width, never scrolling sideways, every card
// reached by Tab. Lines are plain SVG: no package.
import { type RefObject, useLayoutEffect, useRef, useState } from "react";
import { civilDay } from "../documents/describe";
import { Button, Icon, cn } from "../ui";
import { type Card, type Line, cardName, columns, folded } from "./layout";

type PictureProps = {
  cards: Card[];
  lines: Line[];
  onOpen: (card: Card) => void;
  onUndo?: (line: Line) => void;
};

/** Two cards whose left edges are closer than this stand in one column, in px. */
const ONE_COLUMN_PX = 4;
/** How far the bow between two cards of one column reaches to their left, in px. */
const BOW_PX = 22;

type DrawnLine = { key: string; d: string; near: boolean };

export function ColumnsPicture({ cards, lines, onOpen, onUndo }: PictureProps) {
  const [unfolded, setUnfolded] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const places = useRef(new Map<string, HTMLButtonElement>());
  const [chosen, setChosen] = useState<string | null>(cards[0]?.key ?? null);
  const groups = columns(cards).map((column) => ({ ...column, ...folded(column.cards, unfolded) }));
  const more = groups.reduce((sum, group) => sum + group.more, 0);
  const shownKeys = new Set(groups.flatMap((group) => group.shown.map((card) => card.key)));
  const paths = useDrawnLines(box, places, { lines, chosen, keys: [lines, unfolded, chosen, cards] });
  if (cards.length <= 1) return <p className="text-small text-fg-muted">Nichts verknüpft</p>;
  const linesOfChosen = lines.filter((line) => (line.from === chosen || line.to === chosen) && shownKeys.has(line.from) && shownKeys.has(line.to));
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
              // The lines and the list of joins follow the focus as they follow the pointer.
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
        <Button size="small" kind="plain" onClick={() => setUnfolded(true)}>
          und {more} weitere
        </Button>
      )}
      <Joins lines={linesOfChosen} cards={cards} onUndo={onUndo} />
    </div>
  );
}

function useDrawnLines(box: RefObject<HTMLDivElement | null>, places: RefObject<Map<string, HTMLButtonElement>>, { lines, chosen, keys }: { lines: Line[]; chosen: string | null; keys: unknown[] }) {
  const [paths, setPaths] = useState<DrawnLine[]>([]);
  useLayoutEffect(() => {
    const element = box.current;
    if (!element) return;
    const draw = () => {
      const frame = element.getBoundingClientRect();
      const edgesOf = (key: string) => {
        const rect = places.current.get(key)?.getBoundingClientRect();
        return rect ? { left: rect.left - frame.left, right: rect.right - frame.left, middle: rect.top - frame.top + rect.height / 2 } : null;
      };
      setPaths(
        lines.flatMap((line, index) => {
          const from = edgesOf(line.from);
          const to = edgesOf(line.to);
          return from && to ? [{ key: `${index}`, d: curve(from, to), near: line.from === chosen || line.to === chosen }] : [];
        }),
      );
    };
    draw();
    const observer = new ResizeObserver(draw);
    observer.observe(element);
    return () => observer.disconnect();
  }, keys);
  return paths;
}

type Edges = { left: number; right: number; middle: number };

/** The curve between two cards: from the right edge of the left one to the left edge of the other, or a bow at the left of two cards of one column. */
function curve(a: Edges, b: Edges): string {
  const [left, right] = a.left <= b.left ? [a, b] : [b, a];
  if (Math.abs(left.left - right.left) < ONE_COLUMN_PX) {
    const x = left.left;
    return `M ${x} ${left.middle} C ${x - BOW_PX} ${left.middle}, ${x - BOW_PX} ${right.middle}, ${x} ${right.middle}`;
  }
  const mid = (left.right + right.left) / 2;
  return `M ${left.right} ${left.middle} C ${mid} ${left.middle}, ${mid} ${right.middle}, ${right.left} ${right.middle}`;
}

function CardBox({ card, first, onOpen, refFor }: { card: Card; first?: boolean; onOpen: (card: Card) => void; refFor?: (element: HTMLButtonElement | null) => void }) {
  return (
    <button
      ref={refFor}
      type="button"
      title={card.name}
      onClick={() => onOpen(card)}
      className={cn("flex w-full min-w-0 flex-col rounded-control bg-surface px-3 py-2 text-left shadow-panel transition-quick hover:bg-hover", first && "shadow-[inset_0_0_0_1.5px_var(--fg)]")}
    >
      <span className="text-small text-fg-muted">{card.kind}</span>
      {/* A name wraps to two lines, so names that differ only at their end stay told apart. */}
      <span className="line-clamp-2 font-medium break-words">{card.name}</span>
      {(card.day || card.amount) && (
        <span className="flex justify-between gap-2 text-small text-fg-muted tabular-nums">
          <span>{card.day ? civilDay(card.day) : ""}</span>
          <span className="text-fg">{card.amount ?? ""}</span>
        </span>
      )}
    </button>
  );
}

function Joins({ lines, cards, onUndo }: { lines: Line[]; cards: Card[]; onUndo?: (line: Line) => void }) {
  const byKey = new Map(cards.map((card) => [card.key, card]));
  return (
    <ul aria-label="Verbindungen" className="flex flex-col border-t border-line">
      {lines.map((line) => {
        const from = byKey.get(line.from);
        const to = byKey.get(line.to);
        return (
          <li key={`${line.from}-${line.to}`} className="grid grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)_auto] items-center gap-2 border-b border-line py-1.5 text-small">
            <span className="truncate" title={from?.name}>
              {from ? cardName(from) : line.from}
            </span>
            <span className="flex text-fg-muted">
              <Icon name="link" size={14} />
              <span className="sr-only">mit</span>
            </span>
            <span className="truncate" title={to?.name}>
              {to ? cardName(to) : line.to}
            </span>
            <Why line={line} onUndo={onUndo} />
          </li>
        );
      })}
    </ul>
  );
}

function Why({ line, onUndo }: { line: Line; onUndo?: (line: Line) => void }) {
  const [open, setOpen] = useState(false);
  const undoable = line.undoLink !== null || line.undoMove !== null;
  return (
    <span className="flex flex-wrap items-center justify-end gap-1">
      <Button size="small" kind="plain" aria-expanded={open} onClick={() => setOpen(!open)}>
        Warum?
      </Button>
      {undoable && onUndo && (
        <Button size="small" kind="plain" onClick={() => onUndo(line)}>
          Rückgängig
        </Button>
      )}
      {open && <span className="basis-full text-right text-small text-fg-muted">{line.why}</span>}
    </span>
  );
}
