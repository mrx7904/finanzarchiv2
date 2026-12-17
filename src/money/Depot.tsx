import { useState } from "react";
import { type AccountRow, type DepositRow, type DepotValueRow, commands } from "../bindings";
import { LastChange } from "../changes/LastChange";
import { Button, Failure, cn } from "../ui";
import { formatIsoDay } from "./describe";
import { DepotValue } from "./HandDialogs";

// A depot kept by hand in "Konten" (knowledge/decision-statements.md): what was paid in, what it is worth, the bookings
// that may have paid into it and every value with its day. It takes the place of the statements, which a depot has none of.

type DepotFigures = NonNullable<AccountRow["depot"]>;
const LINE = "flex items-center justify-between gap-3 border-t border-line";
/** The words of the button that opens a new value, the same in "Konten" and in "Umsätze". */
export const ADD_VALUE = "Wert eintragen …";

export function Depot({ account, depot, onSaved }: { account: AccountRow; depot: DepotFigures; onSaved: () => void }) {
  const [editing, setEditing] = useState<DepotValueRow | "new" | null>(null);
  const newest = depot.values[0] ?? null;
  return (
    <div data-depot className="-mx-2 flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto px-2 text-small tabular-nums">
      <Figures depot={depot} onAdd={() => setEditing("new")} />
      <Deposits account={account} deposits={depot.deposits} onAnswered={onSaved} />
      <Values values={depot.values} onChoose={setEditing} />
      <LastChange key={depot.lastChange?.change ?? 0} last={depot.lastChange ?? null} onUndone={onSaved} />
      <DepotValue open={editing !== null} account={account} start={editing === "new" ? null : editing} last={newest} onClose={() => setEditing(null)} onSaved={onSaved} />
    </div>
  );
}

/** What was paid in and what the depot is worth, with the button that adds a value beside the newest one. */
export function Figures({ depot, onAdd }: { depot: DepotFigures; onAdd: () => void }) {
  const newest = depot.values[0] ?? null;
  return (
    <div className="flex flex-col">
      <div className={cn(LINE, "py-1.5")}>
        <span className="text-fg-muted">Eingezahlt</span>
        <span>{depot.paidIn}</span>
      </div>
      <div className={cn(LINE, "py-1")}>
        <span className="text-fg-muted">{newest ? `Wert am ${formatIsoDay(newest.day)}` : "Wert"}</span>
        <span className="flex items-center gap-3">
          <span className={newest ? "font-medium" : "text-fg-muted"}>{newest?.text ?? "noch keiner"}</span>
          <Button size="small" onClick={onAdd}>
            {ADD_VALUE}
          </Button>
        </span>
      </div>
      {depot.gain && depot.gainSince && (
        <div className={cn(LINE, "py-1.5")}>
          <span className="text-fg-muted">Wertänderung seit {formatIsoDay(depot.gainSince)}</span>
          <span>{depot.gain}</span>
        </div>
      )}
    </div>
  );
}

type Answer = "once" | "always" | "no";
/** The answer just given, which "Rückgängig" takes back: a move by its pair, a "Nein" by its booking. */
export type Answered = { payee: string } & ({ pair: number } | { declined: number });

/**
 * "Einzahlung?": a "Ja" moves the booking into the depot, "Künftig immer" also the later ones to its payee, a "Nein" is
 * kept. The answer just given stands with its "Rückgängig" until the next one.
 */
function Deposits({ account, deposits, onAnswered }: { account: AccountRow; deposits: DepositRow[]; onAnswered: () => void }) {
  const [failed, setFailed] = useState<string | null>(null);
  const [answered, setAnswered] = useState<Answered | null>(null);
  const settle = <T,>(result: { status: "ok"; data: T } | { status: "error"; error: { message: string } }, next: (data: T) => Answered | null) => {
    if (result.status === "ok") {
      setFailed(null);
      setAnswered(next(result.data));
      onAnswered();
    } else setFailed(result.error.message);
  };
  const answer = async (deposit: DepositRow, how: Answer) => {
    const { booking, payee } = deposit;
    if (how === "no") settle(await commands.declineDepotDeposit(account.id, booking), () => ({ payee, declined: booking }));
    else settle(await commands.moveToHandAccount(booking, account.id, how), (pair) => (pair === null ? null : { payee, pair }));
  };
  const undo = async (given: Answered) => {
    if ("pair" in given) settle(await commands.undoMove(given.pair), () => null);
    else settle(await commands.askDepotDepositAgain(account.id, given.declined), () => null);
  };
  if (deposits.length === 0 && answered === null && failed === null) return null;
  return (
    <section aria-label="Einzahlungen" className="flex flex-col">
      {deposits.length > 0 && <span className="pb-1 font-semibold">Einzahlung? · {deposits.length}</span>}
      {deposits.map((deposit) => (
        <Deposit key={deposit.booking} deposit={deposit} onAnswer={(how) => void answer(deposit, how)} />
      ))}
      {answered && <TakeBack answered={answered} onUndo={() => void undo(answered)} />}
      <Failure text={failed} />
    </section>
  );
}

function Deposit({ deposit, onAnswer }: { deposit: DepositRow; onAnswer: (how: Answer) => void }) {
  return (
    <div data-deposit className="flex flex-col gap-1.5 border-t border-line py-1.5">
      <div className="flex items-center gap-3">
        <span className="shrink-0 text-fg-muted">{formatIsoDay(deposit.day)}</span>
        <span className="min-w-0 flex-1 truncate" title={deposit.payee}>
          {deposit.payee}
        </span>
        <span className="shrink-0">{deposit.amount}</span>
      </div>
      <div className="flex flex-wrap gap-1">
        <Button size="small" onClick={() => onAnswer("once")}>
          Ja, Umbuchung
        </Button>
        <Button size="small" kind="plain" onClick={() => onAnswer("always")}>
          Künftig immer
        </Button>
        <Button size="small" kind="plain" onClick={() => onAnswer("no")}>
          Nein
        </Button>
      </div>
    </div>
  );
}

export function TakeBack({ answered, onUndo }: { answered: Answered; onUndo: () => void }) {
  return (
    <div data-answered className={cn(LINE, "py-1")}>
      <span className="min-w-0 truncate text-fg-muted">
        {answered.payee} {"pair" in answered ? "umgebucht" : "keine Einzahlung"}
      </span>
      <Button size="small" kind="plain" onClick={onUndo}>
        Rückgängig
      </Button>
    </div>
  );
}

/** Every value with its day, the newest first. A row opens it to be changed or removed. */
function Values({ values, onChoose }: { values: DepotValueRow[]; onChoose: (value: DepotValueRow) => void }) {
  if (values.length === 0) return null;
  return (
    <section aria-label="Werte" className="flex flex-col">
      <span className="pb-1 font-semibold">Werte</span>
      {values.map((value) => (
        <button key={value.day} type="button" data-depot-value={value.day} onClick={() => onChoose(value)} className={cn(LINE, "-mx-2 h-8 shrink-0 rounded-row px-2 text-left transition-quick hover:bg-hover")}>
          <span className="text-fg-muted">{formatIsoDay(value.day)}</span>
          <span>{value.text}</span>
        </button>
      ))}
    </section>
  );
}
