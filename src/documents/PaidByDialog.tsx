// "Von jemand anderem bezahlt …": the owner says who paid an invoice and ticks the transfers that gave money back for
// it. The persons, their transfers, which are ticked first and what each gives the invoice come from the core
// (`paid_by_offer`, `mark_paid_by`): the window only shows and sends the choice. One short input (rule 18 of
// knowledge/decision-views.md): a person and ticks, no sentences.
import { useEffect, useState } from "react";
import { type PaidByOffer, commands } from "../bindings";
import { Button, Dialog, Failure, Icon, SelectField, cn } from "../ui";
import { civilDay } from "./describe";

type PaidByDialogProps = {
  open: boolean;
  document: number;
  onClose: () => void;
  onDone: () => void;
};

type Transfer = PaidByOffer["persons"][number]["transfers"][number];

export function PaidByDialog({ open, document, onClose, onDone }: PaidByDialogProps) {
  const { offer, party, ticked, failure, setFailure, choose, toggle } = useOffer(open, document);
  const [busy, setBusy] = useState(false);
  const mark = async () => {
    if (party === null) return;
    setBusy(true);
    const result = await commands.markPaidBy(document, party, ticked);
    setBusy(false);
    if (result.status === "error") {
      setFailure(result.error.message);
      return;
    }
    onDone();
    onClose();
  };
  const person = offer ? personOf(offer, party) : null;
  return (
    <Dialog
      open={open}
      onClose={onClose}
      title="Wer hat die Rechnung bezahlt?"
      actions={
        <>
          <Button kind="plain" onClick={onClose}>
            Abbrechen
          </Button>
          <Button kind="primary" busy={busy} disabled={party === null} onClick={() => void mark()}>
            Als bezahlt markieren
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-3">
        <Failure text={failure} />
        {offer && offer.persons.length === 0 && <span className="text-fg-muted">Keine Überweisung an eine Privatperson</span>}
        {offer && offer.persons.length > 0 && (
          <>
            <SelectField label="Person" value={party === null ? "" : String(party)} onChange={choose} options={[...(party === null ? [{ value: "", label: "Person wählen" }] : []), ...offer.persons.map((one) => ({ value: String(one.party), label: one.name }))]} />
            <div className="flex items-baseline justify-between text-small text-fg-muted">
              <span>Deine Überweisungen</span>
              <span className="tabular-nums">Brutto {offer.gross}</span>
            </div>
            {person && person.transfers.length === 0 && <span className="text-small text-fg-muted">Keine im Zeitraum</span>}
            {person && person.transfers.length > 0 && <Transfers transfers={person.transfers} ticked={ticked} onToggle={toggle} />}
          </>
        )}
      </div>
    </Dialog>
  );
}

/** The offer of the core, the person chosen and the transfers ticked. An offer of an invoice chosen before never stands under the one chosen now. */
function useOffer(open: boolean, document: number) {
  const [offer, setOffer] = useState<PaidByOffer | null>(null);
  const [party, setParty] = useState<number | null>(null);
  const [ticked, setTicked] = useState<number[]>([]);
  const [failure, setFailure] = useState<string | null>(null);
  useEffect(() => {
    if (!open) return;
    let current = true;
    setOffer(null);
    setParty(null);
    setTicked([]);
    setFailure(null);
    void commands.paidByOffer(document).then((result) => {
      if (!current) return;
      if (result.status === "error") {
        setFailure(result.error.message);
        return;
      }
      // Only the one person with transfers in the window is chosen for the owner, never the first of a list.
      const first = result.data.suggested ?? null;
      setOffer(result.data);
      setParty(first);
      setTicked(tickedFirst(result.data, first));
    });
    return () => {
      current = false;
    };
  }, [open, document]);
  const choose = (value: string) => {
    if (value === "") return;
    const chosen = Number(value);
    setParty(chosen);
    if (offer) setTicked(tickedFirst(offer, chosen));
  };
  const toggle = (booking: number) => setTicked((before) => (before.includes(booking) ? before.filter((one) => one !== booking) : [...before, booking]));
  return { offer, party, ticked, failure, setFailure, choose, toggle };
}

function personOf(offer: PaidByOffer, party: number | null) {
  return offer.persons.find((one) => one.party === party) ?? null;
}

/** The transfers the core ticks first for a person. */
function tickedFirst(offer: PaidByOffer, party: number | null): number[] {
  return (personOf(offer, party)?.transfers ?? []).filter((transfer) => transfer.ticked).map((transfer) => transfer.booking);
}

function Transfers({ transfers, ticked, onToggle }: { transfers: Transfer[]; ticked: number[]; onToggle: (booking: number) => void }) {
  return (
    <ul aria-label="Deine Überweisungen" className="flex flex-col">
      {transfers.map((transfer) => {
        const on = ticked.includes(transfer.booking);
        return (
          <li key={transfer.booking} className="border-t border-line first:border-t-0">
            <button type="button" role="checkbox" aria-checked={on} onClick={() => onToggle(transfer.booking)} className="flex w-full items-center gap-2.5 rounded-row px-1.5 py-2 text-left transition-quick hover:bg-hover">
              <span aria-hidden className={cn("flex size-4 shrink-0 items-center justify-center rounded-[4px] transition-quick", on ? "bg-accent text-on-accent" : "shadow-[inset_0_0_0_1px_var(--line-strong)]")}>
                {on && <Icon name="check" size={12} strokeWidth={2.4} />}
              </span>
              <span className="w-20 shrink-0 text-fg-muted tabular-nums">{civilDay(transfer.day)}</span>
              <span className="min-w-0 flex-1 truncate">{transfer.purpose}</span>
              <span className="shrink-0 font-medium tabular-nums">{transfer.amount}</span>
            </button>
          </li>
        );
      })}
    </ul>
  );
}
