// How the picture "Zusammenhang" (#73) places what the core joined. Only placing: every card and line comes from the
// core (`joined_of`), the window derives nothing of the money or the rules.

export type Card = { key: string; kind: string; name: string; day: string | null; amount: string | null };
export type Line = { from: string; to: string; why: string; undoLink: number | null; undoMove: number | null };

/** More than this many cards of one kind fold into "und n weitere". */
export const FOLD = 12;

/** The columns of the picture: documents, bookings, and the rest (account, party, order, tax), each in found order. */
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
export function folded(items: Card[], open: boolean): { shown: Card[]; more: number } {
  const kindOf = (item: Card) => item.kind;
  if (open) return { shown: items, more: 0 };
  const counts = new Map<string, number>();
  const shown: Card[] = [];
  let more = 0;
  for (const item of items) {
    const count = (counts.get(kindOf(item)) ?? 0) + 1;
    counts.set(kindOf(item), count);
    if (count <= FOLD) shown.push(item);
    else more += 1;
  }
  return { shown, more };
}

/** A card by its name, the kind put before it only where the name does not already start with it. */
export function cardName(card: Card): string {
  return card.name.toLowerCase().startsWith(card.kind.toLowerCase()) ? card.name : `${card.kind} ${card.name}`;
}

/** The lines of the picture as a screen reader reads them: "Rechnung Beispiel Musik mit Buchung PayPal Europe". */
export function lineWords(line: Line, cards: Card[]): string {
  const name = (key: string) => {
    const card = cards.find((one) => one.key === key);
    return card ? cardName(card) : key;
  };
  return `${name(line.from)} mit ${name(line.to)}`;
}
