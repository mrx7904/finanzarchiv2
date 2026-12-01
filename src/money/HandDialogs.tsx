import { useEffect, useState } from "react";
import { type CategoryRow, type HandBookingInput_Deserialize as HandBookingInput, commands } from "../bindings";
import { Button, Dialog, Segmented, SelectField, TextField } from "../ui";
import { centsText, signed, typedCents } from "./hand";

// The dialogs of accounts without statements (#68, knowledge/decision-statements.md): "Konto anlegen …", "Startsaldo …"
// and a booking by hand. Only an account without statements takes bookings by hand, so nothing is booked twice.

const today = () => new Date().toISOString().slice(0, 10);

/** "Konto anlegen …": an account without statements, cash or other, with the balance it starts with on a day. */
export function CreateAccount({ open, onClose, onCreated }: { open: boolean; onClose: () => void; onCreated: (account: number) => void }) {
  const [name, setName] = useState("Bargeld");
  const [kind, setKind] = useState("cash");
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
    const cents = typedCents(opening);
    if (cents === null) {
      setError("Bitte den Startsaldo als Betrag eingeben, etwa 120,00.");
      return;
    }
    const result = await commands.createHandAccount(name, kind, opening.trim().startsWith("-") ? -cents : cents, day);
    if (result.status === "ok") {
      onClose();
      onCreated(result.data);
    } else setError(result.error.message);
  };
  return (
    <Dialog
      open={open}
      onClose={onClose}
      size="narrow"
      title="Konto ohne Kontoauszug anlegen"
      actions={
        <>
          <Button onClick={onClose}>Abbrechen</Button>
          <Button kind="primary" onClick={() => void save()}>
            Anlegen
          </Button>
        </>
      }
    >
      <form
        className="flex flex-col gap-3"
        onSubmit={(event) => {
          event.preventDefault();
          void save();
        }}
      >
        <TextField label="Name" value={name} onChange={setName} />
        <Segmented label="Art" value={kind} onChange={setKind} options={[{ value: "cash", label: "Bargeld" }, { value: "other", label: "Anderes Konto" }]} />
        <div className="grid grid-cols-2 gap-3">
          <TextField label="Startsaldo" inputMode="decimal" suffix="€" value={opening} onChange={setOpening} />
          <TextField label="am" type="date" value={day} onChange={setDay} />
        </div>
        {error && <p className="text-small text-danger">{error}</p>}
        <p className="text-small text-fg-muted">Es nimmt Buchungen von Hand und nie einen Kontoauszug. Geld von der Bank hierher ist eine Umbuchung an ihrer Buchung.</p>
      </form>
    </Dialog>
  );
}

/** "Startsaldo …": the balance an account started with, where its statements give none. */
export function OpeningBalance({ open, account, onClose, onSaved }: { open: boolean; account: { id: number; name: string }; onClose: () => void; onSaved: () => void }) {
  const [amount, setAmount] = useState("0");
  const [day, setDay] = useState(today());
  const [error, setError] = useState<string | undefined>();
  useEffect(() => {
    if (open) setError(undefined);
  }, [open]);
  const save = async () => {
    const cents = typedCents(amount);
    if (cents === null) {
      setError("Bitte den Startsaldo als Betrag eingeben, etwa 1.234,56.");
      return;
    }
    const result = await commands.setOpeningBalance(account.id, amount.trim().startsWith("-") ? -cents : cents, day);
    if (result.status === "ok") {
      onClose();
      onSaved();
    } else setError(result.error.message);
  };
  return (
    <Dialog
      open={open}
      onClose={onClose}
      size="narrow"
      title={`Startsaldo von ${account.name}`}
      actions={
        <>
          <Button onClick={onClose}>Abbrechen</Button>
          <Button kind="primary" onClick={() => void save()}>
            Sichern
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-3">
        <div className="grid grid-cols-2 gap-3">
          <TextField label="Betrag" inputMode="decimal" suffix="€" value={amount} onChange={setAmount} />
          <TextField label="am Ende des Tages" type="date" value={day} onChange={setDay} />
        </div>
        {error && <p className="text-small text-danger">{error}</p>}
        <p className="text-small text-fg-muted">Ein Wert von dir. Der Stand gegen die Bank rechnet ab diesem Tag.</p>
      </div>
    </Dialog>
  );
}

export type HandBookingStart = { id: number; day: string; cents: number; party: string; purpose: string; category: number | null };

/** A booking by hand, new on an account without statements or changed (`start`). */
export function HandBooking({ open, account, start, categories, onClose, onSaved }: { open: boolean; account: number | null; start: HandBookingStart | null; categories: CategoryRow[]; onClose: () => void; onSaved: (change: number | null) => void }) {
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
  }, [open, start]);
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
  const shown = categories.filter((row) => row.direction === (incoming ? "in" : "out"));
  return (
    <Dialog
      open={open}
      onClose={onClose}
      title={start ? "Buchung ändern" : "Buchung von Hand"}
      actions={
        <>
          <Button onClick={onClose}>Abbrechen</Button>
          <Button kind="primary" onClick={() => void save()}>
            {start ? "Ändern" : "Buchen"}
          </Button>
        </>
      }
    >
      <form
        className="flex flex-col gap-3"
        onSubmit={(event) => {
          event.preventDefault();
          void save();
        }}
      >
        <Segmented label="Richtung" value={incoming ? "in" : "out"} onChange={(value) => setIncoming(value === "in")} options={[{ value: "out", label: "Ausgabe" }, { value: "in", label: "Einnahme" }]} />
        <div className="grid grid-cols-2 gap-3">
          <TextField label="Tag" type="date" value={day} onChange={setDay} />
          <TextField label="Betrag" inputMode="decimal" suffix="€" value={amount} onChange={setAmount} />
        </div>
        <TextField label={incoming ? "Von wem" : "An wen"} value={party} onChange={setParty} />
        <TextField label="Wofür" value={purpose} onChange={setPurpose} />
        <SelectField label="Kategorie" value={category} onChange={setCategory} options={[{ value: "", label: "Keine" }, ...shown.map((row) => ({ value: String(row.id), label: row.name }))]} />
        {error && <p className="text-small text-danger">{error}</p>}
      </form>
    </Dialog>
  );
}
