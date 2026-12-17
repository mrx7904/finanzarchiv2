// The usual reading an answer took, named under it, and the others as small buttons that each ask anew. No question
// back stands here (knowledge/decision-chat.md, "Asking back").
import type { Reading } from "../bindings";
import { Button } from "../ui";

type ReadingProps = {
  reading: Reading;
  /** A question of the chat runs: no other is asked meanwhile. */
  busy: boolean;
  onAsk: (question: string) => void;
};

export function ReadingLine({ reading, busy, onAsk }: ReadingProps) {
  const offers = reading.offers ?? [];
  return (
    <div role="group" aria-label="Lesart" className="flex flex-wrap items-center gap-2 text-small">
      <span className="mr-1 text-fg-muted">
        Gelesen als {reading.taken}
        {offers.length > 0 && " · Anders gemeint?"}
      </span>
      {offers.map((offer) => (
        <Button key={offer.question} size="small" title={offer.question} disabled={busy} onClick={() => onAsk(offer.question)}>
          {offer.label}
        </Button>
      ))}
    </div>
  );
}
