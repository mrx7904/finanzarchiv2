// The section "Zusammenhang" in the detail of a document and of a booking: how much the archive joined to it, and on
// demand the picture of it. The detail columns are 280 to 520 px wide, too narrow for three columns of cards, so the
// picture opens in a wide dialog of a fixed width (knowledge/decision-views.md, "What belongs together"). A click on a
// card closes it and opens that thing in its view, the arrow of the top bar leads back.
import { createContext, useContext, useEffect, useState } from "react";
import { type JoinedCard, type JoinedRow, commands } from "../bindings";
import { Button, Dialog, Failure, Icon } from "../ui";
import type { Card, Line } from "./layout";
import { ColumnsPicture } from "./Picture";

/** What a click on a card opens, set once by the App, so no detail has to carry it through. */
export const OpenJoined = createContext<((card: JoinedCard) => void) | null>(null);

type Of = { document: number; booking?: undefined } | { booking: number; document?: undefined };

/**
 * How much the section shows: "summary" the count and the picture on demand (the detail of S and of "Umsätze"),
 * "list" what belongs together as rows, "chain" each join with its reason. The first card is the thing itself.
 */
type TogetherShape = "summary" | "list" | "chain";

export function Together({ of, onChanged, shape = "summary" }: { of: Of; onChanged?: () => void; shape?: TogetherShape }) {
  const openCard = useContext(OpenJoined);
  const { joined, failure, undo } = useJoined(of.document ?? null, of.booking ?? null, onChanged);
  const [shown, setShown] = useState(false);
  const cards = (joined?.cards ?? []).map((card) => ({ ...card, day: card.day ?? null, amount: card.amount ?? null }));
  const lines = (joined?.lines ?? []).map((line) => ({ ...line, undoLink: line.undoLink ?? null, undoMove: line.undoMove ?? null }));
  const others = Math.max(0, cards.length - 1);
  const fullOf = (card: Card) => joined?.cards.find((one) => one.key === card.key);
  return (
    <section aria-label="Zusammenhang" className="flex flex-col gap-1.5 border-t border-line pt-3">
      <div className="flex items-center justify-between gap-2">
        <span className="text-small font-medium text-fg-muted">Zusammenhang</span>
        {others > 0 && (
          <Button size="small" kind="plain" aria-haspopup="dialog" onClick={() => setShown(true)}>
            Zeigen
          </Button>
        )}
      </div>
      <Failure text={failure} />
      {joined === null && !failure ? (
        <span className="h-4 w-40 rounded-[4px] bg-field" aria-busy="true" />
      ) : joined !== null ? (
        <span className="flex items-center gap-1.5 text-small text-fg-muted">
          {others > 0 && <Icon name="link" size={14} />}
          {others === 0 ? "Nichts verknüpft" : others === 1 ? "Mit einem weiteren verknüpft" : `Mit ${others} weiteren verknüpft`}
        </span>
      ) : null}
      {shape !== "summary" && others > 0 && <JoinedRows cards={cards} lines={lines} chain={shape === "chain"} onOpen={(card) => {
        const full = fullOf(card);
        if (full) openCard?.(full);
      }} />}
      <Dialog open={shown} onClose={() => setShown(false)} size="wide" title="Zusammenhang" actions={<Button onClick={() => setShown(false)}>Schließen</Button>}>
        <ColumnsPicture
          cards={cards}
          lines={lines}
          onOpen={(card: Card) => {
            const full = fullOf(card);
            setShown(false);
            if (full && openCard) openCard(full);
          }}
          onUndo={(line) => void undo(line)}
        />
      </Dialog>
    </section>
  );
}

/** The picture of a thing chosen before never stands under the one chosen now. */
function useJoined(document: number | null, booking: number | null, onChanged?: () => void) {
  const [joined, setJoined] = useState<JoinedRow | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  useEffect(() => {
    let current = true;
    setJoined(null);
    setFailure(null);
    void commands.joinedOf(document, booking).then((result) => {
      if (!current) return;
      if (result.status === "ok") setJoined(result.data);
      else setFailure(result.error.message);
    });
    return () => {
      current = false;
    };
  }, [document, booking]);
  const undo = async (line: Line) => {
    const refused = await undoJoin(line);
    if (refused !== null) {
      setFailure(refused);
      return;
    }
    const again = await commands.joinedOf(document, booking);
    if (again.status === "ok") setJoined(again.data);
    else setFailure(again.error.message);
    onChanged?.();
  };
  return { joined, failure, undo };
}

/** Undoes the link or the move behind a line; the sentence of the core when it refused, else null. */
async function undoJoin(line: Line): Promise<string | null> {
  if (line.undoLink !== null) {
    const undone = await commands.undoLink(line.undoLink);
    return undone.status === "error" ? undone.error.message : null;
  }
  if (line.undoMove !== null) {
    const undone = await commands.undoMove(line.undoMove);
    return undone.status === "error" ? undone.error.message : null;
  }
  return null;
}

function JoinedRows({ cards, lines, chain, onOpen }: { cards: Card[]; lines: Line[]; chain: boolean; onOpen: (card: Card) => void }) {
  return (
    <ul aria-label="Gehört zusammen" className="flex flex-col">
      {cards.slice(1).map((card) => {
        const line = lines.find((one) => one.from === card.key || one.to === card.key);
        return (
          <li key={card.key} className="border-t border-line">
            <button type="button" onClick={() => onOpen(card)} className="flex w-full items-baseline gap-2 py-1.5 text-left text-small transition-quick hover:bg-hover">
              <span className="w-24 shrink-0 text-fg-muted">{card.kind}</span>
              <span className="min-w-0 flex-1 truncate">{card.name}</span>
              {card.amount && <span className="shrink-0 tabular-nums">{card.amount}</span>}
            </button>
            {chain && line && <p className="pb-1.5 pl-26 text-small text-fg-muted">{line.why}</p>}
          </li>
        );
      })}
    </ul>
  );
}
