// The card of a question back as plain state: what is ticked, the text of "Andere", whether it may be sent and the
// lines the card writes. `AskBack.tsx` draws it.
import type { ChatChoice, ChatChosen, ChatMessageRow, ChatReply, Choosing } from "../bindings";

/** What the owner ticked and wrote in an open card. `otherOn` is the tick of "Andere". */
export type Picking = { picked: number[]; otherOn: boolean; other: string };

/** How the core begins the sentence a reply of choices is kept as. */
const REPLY_OF_CHOICES = "Gemeint: ";

/** One choice or several, for a message kept before it was kept which. */
export function choosingOf(message: Pick<ChatMessageRow, "choosing">): Choosing {
  return message.choosing ?? "one";
}

/** A card as it opens: its preselected choices ticked, for one choice only the first of them. */
export function firstPicking(choices: ChatChoice[], choosing: Choosing): Picking {
  const preselected = choices.flatMap((choice, at) => (choice.preselected ? [at] : []));
  return { picked: choosing === "one" ? preselected.slice(0, 1) : preselected, otherOn: false, other: "" };
}

/** A click on a choice: for one it is the only one ticked, "Andere" too is let go, for several it turns over. */
export function toggled(state: Picking, at: number, choosing: Choosing): Picking {
  if (choosing === "one") return { ...state, picked: [at], otherOn: false };
  const picked = state.picked.includes(at) ? state.picked.filter((one) => one !== at) : [...state.picked, at].sort((one, other) => one - other);
  return { ...state, picked };
}

/** A click on "Andere": for one it takes the place of the choices, for several it turns over. */
export function otherToggled(state: Picking, choosing: Choosing): Picking {
  return choosing === "one" ? { ...state, picked: [], otherOn: true } : { ...state, otherOn: !state.otherOn };
}

/** A text typed into "Andere" ticks it, for one in place of the choices. */
export function withOther(state: Picking, text: string, choosing: Choosing): Picking {
  return { picked: choosing === "one" ? [] : state.picked, otherOn: true, other: text };
}

/** A side and its amount as the core writes them, "Ausgaben 240,00 €". */
const SIDE_AND_AMOUNT = /^(\D+?) (-?[\d.]+,\d{2} €)$/;

/**
 * The amount of a choice as the core writes it, "Ausgaben 2.900,00 €, Einnahmen 3.000,00 €", split into its sides.
 * An amount without a side, as of a document, stands alone.
 */
export function sidesOf(amount: string): { side: string; amount: string }[] {
  return amount.split(", ").map((part) => {
    const held = SIDE_AND_AMOUNT.exec(part);
    return held ? { side: held[1] ?? "", amount: held[2] ?? part } : { side: "", amount: part };
  });
}

/** A card may be sent with a choice ticked or a text in a ticked "Andere". */
export function sendable(state: Picking): boolean {
  return state.picked.length > 0 || (state.otherOn && state.other.trim() !== "");
}

/** "2 von 3 gewählt": the choices ticked of all, "Andere" not counted. */
export function countLine(state: Picking, choices: ChatChoice[]): string {
  return `${state.picked.length} von ${choices.length} gewählt`;
}

/** The reply the card sends: the choices ticked and the text of "Andere" where it is ticked. */
export function replyOf(message: number, state: Picking): ChatReply {
  return { message, chosen: state.picked, other: state.otherOn ? state.other.trim() : "" };
}

/** A sent card as it shows what was sent: the ticks and the text kept with it. */
export function pickingOf(chosen: ChatChosen): Picking {
  return { picked: chosen.picked, otherOn: chosen.other !== "", other: chosen.other };
}

/** "Gewählt: A, B, „text“" of a sent card, and that the owner asked on without a choice. */
export function chosenLine(choices: ChatChoice[], chosen: ChatChosen): string {
  const names = chosen.picked.flatMap((at) => (choices[at] ? [nameOf(choices, choices[at])] : []));
  const other = chosen.other.trim();
  if (names.length === 0 && !other) return "Ohne Auswahl weitergefragt";
  return `Gewählt: ${[...names, ...(other ? [`„${other}“`] : [])].join(", ")}`;
}

/** A label two choices share is told apart by its detail, as the core keeps the reply. */
function nameOf(choices: ChatChoice[], choice: ChatChoice): string {
  const shared = choices.filter((one) => one.label === choice.label).length > 1;
  return shared && choice.detail ? `${choice.label} (${choice.detail})` : choice.label;
}

/**
 * What the owner wrote in a reply to a question back, to stand as the owner's own message: the text of "Andere" kept
 * with the card, empty for a reply of choices alone. Without its card, a sentence the core made of choices is none.
 */
export function ownTextOf(reply: ChatMessageRow, card: ChatMessageRow | undefined): string {
  if (card?.chosen) return card.chosen.other;
  return reply.text.startsWith(REPLY_OF_CHOICES) ? "" : reply.text;
}
