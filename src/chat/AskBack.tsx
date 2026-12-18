// A question back: a card in the answer's column under its sentence, never in the owner's message. One choice or
// several, each with what it holds, always "Andere" with a field, and "Auswahl senden". Sent, it shows what was chosen
// and cannot be sent again (knowledge/decision-chat.md, "Asking back").
import { useId, useState } from "react";
import type { ChatChoice, ChatMessageRow, ChatReply, Choosing } from "../bindings";
import { Button, Failure, Icon, TextField, cn } from "../ui";
import { type Picking, choosingOf, chosenLine, countLine, firstPicking, otherToggled, pickingOf, replyOf, sendable, sidesOf, toggled, withOther } from "./askBackLogic";

const ROW_CLASS = "flex min-h-10 items-center gap-3 border-t border-line px-4 py-2";
const TICK_CLASS = "size-4 shrink-0 accent-(--accent)";

type AskBackProps = {
  message: ChatMessageRow;
  /** A question of the chat runs: nothing is sent meanwhile. */
  busy: boolean;
  /** Sends the reply, and gives back what the core refused, none where it took it. */
  onReply: (reply: ChatReply) => Promise<string | null>;
};

export function AskBack({ message, busy, onReply }: AskBackProps) {
  const choosing = choosingOf(message);
  const chosen = message.chosen ?? null;
  const [state, setState] = useState(() => firstPicking(message.choices, choosing));
  const [sending, setSending] = useState(false);
  const [refused, setRefused] = useState<string | null>(null);
  const shown = chosen ? pickingOf(chosen) : state;
  const locked = chosen !== null || busy || sending;
  const send = async () => {
    setSending(true);
    setRefused(null);
    setRefused(await onReply(replyOf(message.id, state)));
    setSending(false);
  };
  const name = useId();
  const of: RowsOf = { choices: message.choices, choosing, shown, locked, name, change: setState };
  return (
    <section aria-label="Rückfrage" data-asked-back={chosen ? "sent" : "open"} className={cn("flex min-w-0 flex-col overflow-hidden rounded-panel bg-surface", refused && !chosen ? "shadow-[inset_0_0_0_1px_var(--danger)]" : "shadow-panel")}>
      <fieldset disabled={locked} className="flex min-w-0 flex-col">
        <legend className="px-4 pt-3 pb-2 text-small text-fg-muted">{choosing === "one" ? "Eine wählen" : "Mehrere wählen"}</legend>
        {message.choices.map((choice, at) => choiceRow(of, choice, at))}
        {!(chosen && !chosen.other) && otherRow(of)}
      </fieldset>
      <div className="flex min-h-12 flex-wrap items-center gap-3 border-t border-line px-4 py-2 text-small">
        {chosen ? (
          <span className="flex items-center gap-2 text-fg-muted">
            <Icon name="check" size={14} />
            {chosenLine(message.choices, chosen)}
          </span>
        ) : (
          <>
            {refused ? <Failure text={refused} className="mr-auto" /> : <span className="mr-auto text-fg-muted">{choosing === "several" && countLine(state, message.choices)}</span>}
            <Button kind="primary" busy={sending} disabled={busy || !sendable(state)} onClick={() => void send()}>
              Auswahl senden
            </Button>
          </>
        )}
      </div>
    </section>
  );
}

type RowsOf = { choices: ChatChoice[]; choosing: Choosing; shown: Picking; locked: boolean; name: string; change: (update: (state: Picking) => Picking) => void };

/** A choice: its tick, its label with what tells it apart, how many bookings and how much it holds. */
function choiceRow(of: RowsOf, choice: ChatChoice, at: number) {
  return (
    <label key={at} className={cn(ROW_CLASS, !of.locked && "transition-quick hover:bg-hover")}>
      <input type={of.choosing === "one" ? "radio" : "checkbox"} name={of.name} checked={of.shown.picked.includes(at)} onChange={() => of.change((state) => toggled(state, at, of.choosing))} className={TICK_CLASS} />
      <span className="min-w-0 flex-1">
        {choice.label}
        {choice.detail && <span className="ml-2 text-small text-fg-muted">{choice.detail}</span>}
      </span>
      {typeof choice.count === "number" && <span className="shrink-0 text-small text-fg-muted tabular-nums">{choice.count === 1 ? "1 Buchung" : `${choice.count} Buchungen`}</span>}
      {choice.amount && heldAmounts(choice.amount)}
    </label>
  );
}

/** What a choice holds, a line for each side: "Ausgaben" muted before its amount. */
function heldAmounts(amount: string) {
  return (
    <span className="flex min-w-28 shrink-0 flex-col items-end tabular-nums">
      {sidesOf(amount).map((held) => (
        <span key={held.side + held.amount} className="whitespace-nowrap">
          {held.side && <span className="mr-1.5 text-small text-fg-muted">{held.side}</span>}
          <span className="font-medium">{held.amount}</span>
        </span>
      ))}
    </span>
  );
}

/** "Andere" with its field: a text typed there ticks it and counts as the owner's own sentence. */
function otherRow(of: RowsOf) {
  return (
    <div className={ROW_CLASS}>
      <label className="flex shrink-0 items-center gap-3">
        <input type={of.choosing === "one" ? "radio" : "checkbox"} name={of.name} checked={of.shown.otherOn} onChange={() => of.change((state) => otherToggled(state, of.choosing))} className={TICK_CLASS} />
        Andere
      </label>
      <TextField
        label="Eigene Antwort"
        hideLabel
        value={of.shown.other}
        onChange={(text) => of.change((state) => withOther(state, text, of.choosing))}
        placeholder={of.choosing === "one" ? "Was meinst du?" : "Was gehört noch dazu?"}
        className="flex-1"
      />
    </div>
  );
}
