import { useState } from "react";
import { type AccountRow, type DepositRow, type DepotValueRow, commands } from "../bindings";
import { Button, Failure, cn } from "../ui";
import { formatIsoDay } from "./describe";
import { DepotValue } from "./HandDialogs";

// A depot kept by hand in "Konten" (knowledge/decision-statements.md): what was paid in, what it is worth, the bookings
// that may have paid into it and every value with its day. It takes the place of the statements, which a depot has none of.

type DepotFigures = NonNullable<AccountRow["depot"]>;
const LINE = "flex items-center justify-between gap-3 border-t border-line";

export function Depot({ account, depot, onSaved }: { account: AccountRow; depot: DepotFigures; onSaved: () => void }) {
  const [editing, setEditing] = useState<DepotValueRow | "new" | null>(null);
  const newest = depot.values[0] ?? null;
  return (
    <div data-depot className="-mx-2 flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto px-2 text-small tabular-nums">
      <div className="flex flex-col">
        <div className={cn(LINE, "py-1.5")}>
          <span className="text-fg-muted">Eingezahlt</span>
          <span>{depot.paidIn}</span>
        </div>
        <div className={cn(LINE, "py-1.5")}>
          <span className="text-fg-muted">{newest ? `Wert am ${formatIsoDay(newest.day)}` : "Wert"}</span>
          <span className={newest ? "font-medium" : "text-fg-muted"}>{newest?.text ?? "noch keiner"}</span>
        </div>
        {depot.gain && depot.gainSince && (
          <div className={cn(LINE, "py-1.5")}>
            <span className="text-fg-muted">Wertänderung seit {formatIsoDay(depot.gainSince)}</span>
            <span>{depot.gain}</span>
          </div>
        )}
      </div>
      <Deposits account={account} deposits={depot.deposits} onAnswered={onSaved} />
      <Values values={depot.values} onAdd={() => setEditing("new")} onChoose={setEditing} />
      <DepotValue open={editing !== null} account={account} start={editing === "new" ? null : editing} last={newest} onClose={() => setEditing(null)} onSaved={onSaved} />
    </div>
  );
}

type Answer = "once" | "always" | "no";

/**
 * "Einzahlung?": a "Ja" moves the booking into the depot, "Künftig immer" also the later ones to its payee, a "Nein" is
 * kept. The move just made stands with its "Rückgängig" until the next answer.
 */
function Deposits({ account, deposits, onAnswered }: { account: AccountRow; deposits: DepositRow[]; onAnswered: () => void }) {
  const [failed, setFailed] = useState<string | null>(null);
  const [moved, setMoved] = useState<{ pair: number; payee: string } | null>(null);
  const answer = async (deposit: DepositRow, how: Answer) => {
    const result = how === "no" ? await commands.declineDepotDeposit(account.id, deposit.booking) : await commands.moveToHandAccount(deposit.booking, account.id, how);
    if (result.status === "ok") {
      setFailed(null);
      setMoved(result.data === null ? null : { pair: result.data, payee: deposit.payee });
      onAnswered();
    } else setFailed(result.error.message);
  };
  const undo = async (pair: number) => {
    const result = await commands.undoMove(pair);
    if (result.status === "ok") {
      setMoved(null);
      onAnswered();
    } else setFailed(result.error.message);
  };
  if (deposits.length === 0 && moved === null && failed === null) return null;
  return (
    <section aria-label="Einzahlungen" className="flex flex-col">
      {deposits.length > 0 && <span className="pb-1 font-semibold">Einzahlung? · {deposits.length}</span>}
      {deposits.map((deposit) => (
        <div key={deposit.booking} data-deposit className="flex flex-col gap-1.5 border-t border-line py-1.5">
          <div className="flex items-center gap-3">
            <span className="shrink-0 text-fg-muted">{formatIsoDay(deposit.day)}</span>
            <span className="min-w-0 flex-1 truncate" title={deposit.payee}>
              {deposit.payee}
            </span>
            <span className="shrink-0">{deposit.amount}</span>
          </div>
          <div className="flex flex-wrap gap-1">
            <Button size="small" onClick={() => void answer(deposit, "once")}>
              Ja, Umbuchung
            </Button>
            <Button size="small" kind="plain" onClick={() => void answer(deposit, "always")}>
              Künftig immer
            </Button>
            <Button size="small" kind="plain" onClick={() => void answer(deposit, "no")}>
              Nein
            </Button>
          </div>
        </div>
      ))}
      {moved && (
        <div className={cn(LINE, "py-1")}>
          <span className="min-w-0 truncate text-fg-muted">{moved.payee} umgebucht</span>
          <Button size="small" kind="plain" onClick={() => void undo(moved.pair)}>
            Rückgängig
          </Button>
        </div>
      )}
      <Failure text={failed} />
    </section>
  );
}

/** Every value with its day, the newest first. A row opens it to be changed or removed. */
function Values({ values, onAdd, onChoose }: { values: DepotValueRow[]; onAdd: () => void; onChoose: (value: DepotValueRow) => void }) {
  return (
    <section aria-label="Werte" className="flex flex-col">
      <div className="flex items-center justify-between gap-2 pb-1">
        <span className="font-semibold">Werte</span>
        <Button size="small" onClick={onAdd}>
          Wert am …
        </Button>
      </div>
      {values.map((value) => (
        <button key={value.day} type="button" data-depot-value={value.day} onClick={() => onChoose(value)} className={cn(LINE, "-mx-2 h-8 shrink-0 rounded-row px-2 text-left transition-quick hover:bg-hover")}>
          <span className="text-fg-muted">{formatIsoDay(value.day)}</span>
          <span>{value.text}</span>
        </button>
      ))}
    </section>
  );
}
