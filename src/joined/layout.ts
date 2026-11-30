// How the picture "Zusammenhang" (#73) places what the core joined. Only placing: every card and line comes from the
// core (`joined_of`), the window derives nothing of the money or the rules.

export type Card = { key: string; kind: string; name: string; day: string | null; amount: string | null };
export type Line = { from: string; to: string; why: string; undoLink: number | null; undoMove: number | null };

/** More than this many cards of one kind fold into "und n weitere". */
export const FOLD = 12;

/** Variant A, "Kette": each card under the one it was reached from, with its depth and the line that leads to it. */
export function chain(cards: Card[], lines: Line[]): { card: Card; depth: number; line: Line | null }[] {
  const first = cards[0];
  if (!first) return [];
  const byKey = new Map(cards.map((card) => [card.key, card]));
  const placed: { card: Card; depth: number; line: Line | null }[] = [];
  const seen = new Set<string>();
  const visit = (key: string, depth: number, line: Line | null) => {
    const card = byKey.get(key);
    if (!card || seen.has(key)) return;
    seen.add(key);
    placed.push({ card, depth, line });
    for (const next of lines) {
      const other = next.from === key ? next.to : next.to === key ? next.from : null;
      if (other && !seen.has(other)) visit(other, depth + 1, next);
    }
  };
  visit(first.key, 0, null);
  // A card the walk did not reach still shows, at the first level.
  for (const card of cards) if (!seen.has(card.key)) placed.push({ card, depth: 1, line: null });
  return placed;
}

/** Variant B, "Spalten": documents, bookings, and the rest (account, party, order, tax), each column in found order. */
export function columns(cards: Card[]): { title: string; cards: Card[] }[] {
  const of = (test: (card: Card) => boolean) => cards.filter(test);
  const isDocument = (card: Card) => card.key.startsWith("document:");
  const isBooking = (card: Card) => card.key.startsWith("booking:");
  return [
    { title: "Dokumente", cards: of(isDocument) },
    { title: "Buchungen", cards: of(isBooking) },
    { title: "Konto, Partner, Steuer", cards: of((card) => !isDocument(card) && !isBooking(card)) },
  ].filter((column) => column.cards.length > 0);
}

/** The cards of one kind shown, and how many fold away, unless the owner opened them. */
export function folded<T extends { card: Card } | Card>(items: T[], open: boolean): { shown: T[]; more: number } {
  const kindOf = (item: T) => ("card" in item ? item.card.kind : item.kind);
  if (open) return { shown: items, more: 0 };
  const counts = new Map<string, number>();
  const shown: T[] = [];
  let more = 0;
  for (const item of items) {
    const count = (counts.get(kindOf(item)) ?? 0) + 1;
    counts.set(kindOf(item), count);
    if (count <= FOLD) shown.push(item);
    else more += 1;
  }
  return { shown, more };
}

/** The lines of the picture as a screen reader reads them: "Rechnung X ist verbunden mit Buchung Y". */
export function lineWords(line: Line, cards: Card[]): string {
  const name = (key: string) => {
    const card = cards.find((one) => one.key === key);
    return card ? `${card.kind} ${card.name}` : key;
  };
  return `${name(line.from)} mit ${name(line.to)}`;
}
