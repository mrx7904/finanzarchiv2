import { useEffect, useState } from "react";
import { type AccountRemoval, type CategoryRow, type HandBookingInput_Deserialize as HandBookingInput, type HandKind, commands } from "../bindings";
import { Button, Consequences, Dialog, Failure, Segmented, SelectField, Switch, TextField } from "../ui";
import { localDay } from "../ui/day";
import { categoryOptions, formatIsoDay } from "./describe";
import { FormDialog } from "./FormDialog";
import { centsText, signed, signedCentsText, typedCents, typedSignedCents } from "./hand";

// The dialogs of accounts without statements (knowledge/decision-statements.md): "Konto anlegen …", "Startsaldo …", a
// booking by hand, "Wert am …" of a depot and "Umbuchung nach …". Only an account without statements takes bookings by
// hand, so nothing is booked twice.

// The owner's day, not the one of UTC: just after midnight that was yesterday.
const today = () => localDay(new Date());

/** The name "Konto anlegen …" proposes for a kind, replaced only while the owner has typed none of their own. */
const KIND_NAMES: Record<HandKind, string> = { cash: "Bargeld", depot: "Depot", other: "" };

/** An account without statements, cash, a depot or other, with the balance it starts with on a day, for a depot what it is worth. */
export function CreateAccount({ open, onClose, onCreated }: { open: boolean; onClose: () => void; onCreated: (account: number) => void }) {
  const [name, setName] = useState("Bargeld");
  const [kind, setKind] = useState<HandKind>("cash");
  const [opening, setOpening] = useState("0");
  const [day, setDay] = useState(today());
  const [error, setError] = useState<string | undefined>();
  useEffect(() => {
    if (!open) return;
    setName("Bargeld");
    setKind("cash");
    setOpening("0");
    setDay(today());
    setError(undefined);
  }, [open]);
  const save = async () => {
    const cents = typedSignedCents(opening);
    if (cents === null) {
      setError(`Bitte den ${kind === "depot" ? "Wert" : "Startsaldo"} als Betrag eingeben, etwa 120,00.`);
      return;
    }
    const result = await commands.createHandAccount({ name, kind, openingCents: cents, openingDay: day });
    if (result.status === "ok") {
      onClose();
      onCreated(result.data);
    } else setError(result.error.message);
  };
  return (
    <FormDialog open={open} onClose={onClose} size="narrow" title="Konto ohne Kontoauszug anlegen" submit="Anlegen" onSubmit={() => void save()} formClassName="flex flex-col gap-3">
      <TextField label="Name" value={name} onChange={setName} />
      <Segmented
        label="Art"
        value={kind}
        onChange={(value) => {
          if (name.trim() === KIND_NAMES[kind]) setName(KIND_NAMES[value]);
          setKind(value);
        }}
        options={[{ value: "cash", label: "Bargeld" }, { value: "depot", label: "Depot" }, { value: "other", label: "Anderes" }]}
      />
      <div className="grid grid-cols-2 gap-3">
        {/* A depot starts with what it is worth that day, its first value, never with a balance. */}
        <TextField label={kind === "depot" ? "Wert" : "Startsaldo"} inputMode="decimal" suffix="€" value={opening} onChange={setOpening} />
        <TextField label="am" type="date" value={day} onChange={setDay} />
      </div>
      {error && <p className="text-small text-danger">{error}</p>}
      {kind !== "depot" && <p className="text-small text-fg-muted">Es nimmt Buchungen von Hand und nie einen Kontoauszug. Geld von der Bank hierher ist eine Umbuchung an ihrer Buchung.</p>}
    </FormDialog>
  );
}

/** The booking of a statement moved money into an account without statements. With
 *  "Künftig immer" the core moves every later booking to the same payee there by itself, as for a savings plan. */
export function MoveTo({ open, booking, accounts, onClose, onMoved }: { open: boolean; booking: number; accounts: { id: number; name: string }[]; onClose: () => void; onMoved: () => void }) {
  const [account, setAccount] = useState("");
  const [always, setAlways] = useState(false);
  const [failed, setFailed] = useState<string | null>(null);
  useEffect(() => {
    if (!open) return;
    setAccount(String(accounts[0]?.id ?? ""));
    setAlways(false);
    setFailed(null);
    // oxlint-disable-next-line react-hooks/exhaustive-deps -- only when it opens: a reload of the list beside it must not put back what the owner chose
  }, [open]);
  const move = async () => {
    if (!account) return;
    const moved = await commands.moveToHandAccount(booking, Number(account), always ? "always" : "once");
    if (moved.status === "ok") {
      onClose();
      onMoved();
    } else setFailed(moved.error.message);
  };
  return (
    <FormDialog open={open} onClose={onClose} size="narrow" title="Wohin geht die Umbuchung?" submit="Umbuchen" submitDisabled={!account} onSubmit={() => void move()} formClassName="flex flex-col gap-3">
      <SelectField label="Konto" value={account} onChange={setAccount} options={accounts.map((one) => ({ value: String(one.id), label: one.name }))} />
      <Switch label="Künftig immer" checked={always} onChange={setAlways} />
      <Failure text={failed} />
    </FormDialog>
  );
}

/** What a depot is worth at the end of a day, on any day from its opening on. New it opens on today with the newest value;
 *  a value of the list (`start`) opens to be changed, also to another day, or removed. */
export function DepotValue({ open, account, start, last, onClose, onSaved }: { open: boolean; account: { id: number; name: string }; start: { day: string; cents: number } | null; last: { cents: number } | null; onClose: () => void; onSaved: () => void }) {
  const [amount, setAmount] = useState("");
  const [day, setDay] = useState(today());
  const [error, setError] = useState<string | undefined>();
  useEffect(() => {
    if (!open) return;
    const shown = start ?? last;
    setAmount(shown ? signedCentsText(shown.cents) : "");
    setDay(start?.day ?? today());
    setError(undefined);
    // oxlint-disable-next-line react-hooks/exhaustive-deps -- only when it opens: a reload of the list beside it must not put back what the owner typed
  }, [open]);
  const settle = (result: { status: "ok" } | { status: "error"; error: { message: string } }) => {
    if (result.status === "ok") {
      onClose();
      onSaved();
    } else setError(result.error.message);
  };
  const save = async () => {
    const cents = typedSignedCents(amount);
    if (cents === null) {
      setError("Bitte den Wert als Betrag eingeben, etwa 1.234,56.");
      return;
    }
    if (start) settle(await commands.changeDepotValue(account.id, { from: start.day, cents, on: day }));
    else settle(await commands.setDepotValue(account.id, cents, day));
  };
  const remove = async (day: string) => settle(await commands.removeDepotValue(account.id, day));
  const removeButton = start && (
    <Button kind="plain" icon="trash" onClick={() => void remove(start.day)}>
      Entfernen
    </Button>
  );
  return (
    <FormDialog open={open} onClose={onClose} size="narrow" title={start ? `Wert vom ${formatIsoDay(start.day)}` : `Was ist ${account.name} wert?`} submit="Sichern" onSubmit={() => void save()} extra={removeButton} formClassName="flex flex-col gap-3">
      <div className="grid grid-cols-2 gap-3">
        <TextField label="Wert" inputMode="decimal" suffix="€" value={amount} onChange={setAmount} />
        <TextField label="am Ende des Tages" type="date" value={day} onChange={setDay} />
      </div>
      {error && <p className="text-small text-danger">{error}</p>}
    </FormDialog>
  );
}

/** What goes with an account without statements, in words for the question before it. */
export function removalGoes(name: string, removal: AccountRemoval): string[] {
  const goes = [`Das Konto ${name}`];
  if (removal.bookings > 0) goes.push(removal.bookings === 1 ? "Eine Buchung von Hand" : `${removal.bookings} Buchungen von Hand`);
  if (removal.moves > 0) goes.push(removal.moves === 1 ? "Eine Umbuchung in dieses Konto" : `${removal.moves} Umbuchungen in dieses Konto`);
  return goes;
}

/** An account without statements goes with its bookings by hand and its moves. */
export function RemoveAccount({ open, account, onClose, onRemoved }: { open: boolean; account: { id: number; name: string }; onClose: () => void; onRemoved: () => void }) {
  const [removal, setRemoval] = useState<AccountRemoval | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  useEffect(() => {
    if (!open) return;
    let current = true;
    setRemoval(null);
    setFailed(null);
    void commands.handAccountRemoval(account.id).then((result) => {
      if (!current) return;
      if (result.status === "ok") setRemoval(result.data);
      else setFailed(result.error.message);
    });
    return () => {
      current = false;
    };
  }, [open, account.id]);
  const remove = async () => {
    const result = await commands.removeHandAccount(account.id);
    if (result.status === "ok") {
      onClose();
      onRemoved();
    } else setFailed(result.error.message);
  };
  return (
    <Dialog
      open={open}
      onClose={onClose}
      size="narrow"
      title={`${account.name} entfernen?`}
      actions={
        <>
          <Button onClick={onClose}>Abbrechen</Button>
          <Button kind="danger" icon="trash" disabled={removal === null} onClick={() => void remove()}>
            Entfernen
          </Button>
        </>
      }
    >
      {removal && (
        <Consequences
          goes={removalGoes(account.name, removal)}
          stays={removal.moves > 0 ? ["Die Buchungen der Kontoauszüge, sie zählen wieder als Ausgabe oder Einnahme"] : undefined}
        />
      )}
      <Failure text={failed} />
    </Dialog>
  );
}

/** The balance an account started with, where its statements give none. It opens with the value the owner saved, so
 *  looking at it and saving changes nothing. An account without statements starts at the start of its day, one with
 *  statements at its end. */
export function OpeningBalance({ open, account, opening, byHand, onClose, onSaved }: { open: boolean; account: { id: number; name: string }; opening: { day: string; cents: number } | null; byHand: boolean; onClose: () => void; onSaved: () => void }) {
  const [amount, setAmount] = useState("0");
  const [day, setDay] = useState(today());
  const [error, setError] = useState<string | undefined>();
  useEffect(() => {
    if (!open) return;
    setAmount(opening ? signedCentsText(opening.cents) : "0");
    setDay(opening?.day ?? today());
    setError(undefined);
    // oxlint-disable-next-line react-hooks/exhaustive-deps -- only when it opens: a reload of the list beside it must not put back what the owner typed
  }, [open]);
  const save = async () => {
    const cents = typedSignedCents(amount);
    if (cents === null) {
      setError("Bitte den Startsaldo als Betrag eingeben, etwa 1.234,56.");
      return;
    }
    const result = await commands.setOpeningBalance(account.id, cents, day);
    if (result.status === "ok") {
      onClose();
      onSaved();
    } else setError(result.error.message);
  };
  return (
    <FormDialog open={open} onClose={onClose} size="narrow" title={`Startsaldo von ${account.name}`} submit="Sichern" onSubmit={() => void save()} formClassName="flex flex-col gap-3">
      <div className="grid grid-cols-2 gap-3">
        <TextField label="Betrag" inputMode="decimal" suffix="€" value={amount} onChange={setAmount} />
        <TextField label={byHand ? "am Beginn des Tages" : "am Ende des Tages"} type="date" value={day} onChange={setDay} />
      </div>
      {error && <p className="text-small text-danger">{error}</p>}
      <p className="text-small text-fg-muted">{byHand ? "Ein Wert von dir. Buchungen ab diesem Tag zählen dazu." : "Ein Wert von dir. Der Stand gegen die Bank rechnet ab diesem Tag."}</p>
    </FormDialog>
  );
}

export type HandBookingStart = { id: number; day: string; cents: number; party: string; purpose: string; category: number | null };

/** A booking by hand, new on an account without statements or changed (`start`). */
export function HandBooking({ open, account, start, categories, onClose, onSaved }: { open: boolean; account: number | null; start: HandBookingStart | null; categories: CategoryRow[]; onClose: () => void; onSaved: (change: number | null) => void }) {
  const form = useHandBookingForm(open, start);
  const { day, amount, incoming, party, purpose, category, setError } = form;
  const save = async () => {
    const cents = typedCents(amount);
    if (cents === null || cents === 0) {
      setError("Bitte einen Betrag eingeben, etwa 12,50.");
      return;
    }
    const booking: HandBookingInput = { day, cents: signed(cents, incoming), party, purpose, category: category ? Number(category) : null };
    if (start) {
      const changed = await commands.changeHandBooking(start.id, booking);
      if (changed.status === "ok") {
        onClose();
        onSaved(changed.data);
      } else setError(changed.error.message);
      return;
    }
    if (account === null) return;
    const added = await commands.addHandBooking(account, booking);
    if (added.status === "ok") {
      onClose();
      onSaved(null);
    } else setError(added.error.message);
  };
  return (
    <FormDialog open={open} onClose={onClose} title={start ? "Buchung ändern" : "Buchung von Hand"} submit={start ? "Ändern" : "Buchen"} onSubmit={() => void save()} formClassName="flex flex-col gap-3">
      <HandBookingFields form={form} categories={categories} />
    </FormDialog>
  );
}

/** The fields of a booking by hand, filled anew each time the dialog opens. */
function useHandBookingForm(open: boolean, start: HandBookingStart | null) {
  const [day, setDay] = useState(today());
  const [amount, setAmount] = useState("");
  const [incoming, setIncoming] = useState(false);
  const [party, setParty] = useState("");
  const [purpose, setPurpose] = useState("");
  const [category, setCategory] = useState("");
  const [error, setError] = useState<string | undefined>();
  useEffect(() => {
    if (!open) return;
    setDay(start?.day ?? today());
    setAmount(start ? centsText(start.cents) : "");
    setIncoming(start ? start.cents > 0 : false);
    setParty(start?.party ?? "");
    setPurpose(start?.purpose ?? "");
    setCategory(start?.category == null ? "" : String(start.category));
    setError(undefined);
    // oxlint-disable-next-line react-hooks/exhaustive-deps -- only when it opens: `start` is made anew on every render of the list beside it, and a reload by the intake would put back what the owner typed
  }, [open]);
  return { day, setDay, amount, setAmount, incoming, setIncoming, party, setParty, purpose, setPurpose, category, setCategory, error, setError };
}

function HandBookingFields({ form, categories }: { form: ReturnType<typeof useHandBookingForm>; categories: CategoryRow[] }) {
  const { day, setDay, amount, setAmount, incoming, setIncoming, party, setParty, purpose, setPurpose, category, setCategory, error } = form;
  const ofDirection = categories.filter((row) => row.direction === (incoming ? "in" : "out"));
  return (
    <>
      <Segmented
        label="Richtung"
        value={incoming ? "in" : "out"}
        onChange={(value) => {
          setIncoming(value === "in");
          // A category of the other direction would be saved unseen.
          if (category && !categories.some((row) => String(row.id) === category && row.direction === value)) setCategory("");
        }}
        options={[{ value: "out", label: "Ausgabe" }, { value: "in", label: "Einnahme" }]} />
      <div className="grid grid-cols-2 gap-3">
        <TextField label="Tag" type="date" value={day} onChange={setDay} />
        <TextField label="Betrag" inputMode="decimal" suffix="€" value={amount} onChange={setAmount} />
      </div>
      <TextField label={incoming ? "Von wem" : "An wen"} value={party} onChange={setParty} />
      <TextField label="Wofür" value={purpose} onChange={setPurpose} />
      <SelectField label="Kategorie" value={category} onChange={setCategory} options={[{ value: "", label: "Keine" }, ...categoryOptions(ofDirection)]} />
      {error && <p className="text-small text-danger">{error}</p>}
    </>
  );
}
