import { useEffect, useState } from "react";
import { type AccountRemoval, type CategoryRow, type HandBookingInput_Deserialize as HandBookingInput, commands } from "../bindings";
import { Button, Consequences, Dialog, Failure, Segmented, SelectField, Switch, TextField } from "../ui";
import { localDay } from "../ui/day";
import { centsText, signed, typedCents } from "./hand";

// The dialogs of accounts without statements (#68, knowledge/decision-statements.md): "Konto anlegen …", "Startsaldo …"
// and a booking by hand. Only an account without statements takes bookings by hand, so nothing is booked twice. Since
// #160 also a depot: "Wert am …", and "Umbuchung nach …" with "Künftig immer".

// The owner's day, not the one of UTC (#130): just after midnight that was yesterday.
const today = () => localDay(new Date());

/** The name "Konto anlegen …" proposes for a kind, replaced only while the owner has typed none of their own. */
const KIND_NAMES: Record<string, string> = { cash: "Bargeld", depot: "Depot", other: "" };

/** "Konto anlegen …": an account without statements, cash, a depot (#160) or other, with the balance it starts with on
 *  a day. */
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
        <Segmented
          label="Art"
          value={kind}
          onChange={(value) => {
            if (name.trim() === (KIND_NAMES[kind] ?? "")) setName(KIND_NAMES[value] ?? "");
            setKind(value);
          }}
          options={[{ value: "cash", label: "Bargeld" }, { value: "depot", label: "Depot" }, { value: "other", label: "Anderes" }]}
        />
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

/** "Umbuchung nach …" (#68, #160): the booking of a statement moved money into an account without statements. With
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
    // Only when it opens: a reload of the list beside it must not put back what the owner chose.
    // oxlint-disable-next-line react-hooks/exhaustive-deps
  }, [open]);
  const move = async () => {
    if (!account) return;
    const moved = await commands.moveToHandAccount(booking, Number(account), always);
    if (moved.status === "ok") {
      onClose();
      onMoved();
    } else setFailed(moved.error.message);
  };
  return (
    <Dialog
      open={open}
      onClose={onClose}
      size="narrow"
      title="Wohin geht die Umbuchung?"
      actions={
        <>
          <Button onClick={onClose}>Abbrechen</Button>
          <Button kind="primary" disabled={!account} onClick={() => void move()}>
            Umbuchen
          </Button>
        </>
      }
    >
      <form
        className="flex flex-col gap-3"
        onSubmit={(event) => {
          event.preventDefault();
          void move();
        }}
      >
        <SelectField label="Konto" value={account} onChange={setAccount} options={accounts.map((one) => ({ value: String(one.id), label: one.name }))} />
        <Switch label="Künftig immer" checked={always} onChange={setAlways} />
        <Failure text={failed} />
      </form>
    </Dialog>
  );
}

/** "Wert am …" (#160): what a depot is worth at the end of a day, as often as the owner likes. It opens with the last
 *  value, and that one can be taken away again. */
export function DepotValue({ open, account, last, onClose, onSaved }: { open: boolean; account: { id: number; name: string }; last: { day: string; cents: number } | null; onClose: () => void; onSaved: () => void }) {
  const [amount, setAmount] = useState("");
  const [day, setDay] = useState(today());
  const [error, setError] = useState<string | undefined>();
  useEffect(() => {
    if (!open) return;
    setAmount(last ? `${last.cents < 0 ? "-" : ""}${centsText(last.cents)}` : "");
    setDay(today());
    setError(undefined);
    // Only when it opens: a reload of the list beside it must not put back what the owner typed.
    // oxlint-disable-next-line react-hooks/exhaustive-deps
  }, [open]);
  const save = async () => {
    const cents = typedCents(amount);
    if (cents === null) {
      setError("Bitte den Wert als Betrag eingeben, etwa 1.234,56.");
      return;
    }
    const result = await commands.setDepotValue(account.id, amount.trim().startsWith("-") ? -cents : cents, day);
    if (result.status === "ok") {
      onClose();
      onSaved();
    } else setError(result.error.message);
  };
  const removeLast = async () => {
    if (!last) return;
    const result = await commands.removeDepotValue(account.id, last.day);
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
      title={`Was ist ${account.name} wert?`}
      actions={
        <>
          {last && (
            <Button kind="plain" onClick={() => void removeLast()}>
              Wert vom {last.day.split("-").reverse().join(".")} entfernen
            </Button>
          )}
          <Button onClick={onClose}>Abbrechen</Button>
          <Button kind="primary" onClick={() => void save()}>
            Sichern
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
        <div className="grid grid-cols-2 gap-3">
          <TextField label="Wert" inputMode="decimal" suffix="€" value={amount} onChange={setAmount} />
          <TextField label="am Ende des Tages" type="date" value={day} onChange={setDay} />
        </div>
        {error && <p className="text-small text-danger">{error}</p>}
      </form>
    </Dialog>
  );
}

/** What goes with an account without statements, in words for the question before it (#123). */
export function removalGoes(name: string, removal: AccountRemoval): string[] {
  const goes = [`Das Konto ${name}`];
  if (removal.bookings > 0) goes.push(removal.bookings === 1 ? "Eine Buchung von Hand" : `${removal.bookings} Buchungen von Hand`);
  if (removal.moves > 0) goes.push(removal.moves === 1 ? "Eine Umbuchung in dieses Konto" : `${removal.moves} Umbuchungen in dieses Konto`);
  return goes;
}

/** "Konto entfernen …": an account without statements goes with its bookings by hand and its moves (#123). */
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

/** "Startsaldo …": the balance an account started with, where its statements give none. It opens with the value the
 *  owner saved (#127), so looking at it and saving changes nothing. An account without statements starts at the start of
 *  its day, one with statements at its end. */
export function OpeningBalance({ open, account, start, byHand, onClose, onSaved }: { open: boolean; account: { id: number; name: string }; start: { day: string; cents: number } | null; byHand: boolean; onClose: () => void; onSaved: () => void }) {
  const [amount, setAmount] = useState("0");
  const [day, setDay] = useState(today());
  const [error, setError] = useState<string | undefined>();
  useEffect(() => {
    if (!open) return;
    setAmount(start ? `${start.cents < 0 ? "-" : ""}${centsText(start.cents)}` : "0");
    setDay(start?.day ?? today());
    setError(undefined);
    // Only when it opens: a reload of the list beside it must not put back what the owner typed.
    // oxlint-disable-next-line react-hooks/exhaustive-deps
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
      <form
        className="flex flex-col gap-3"
        onSubmit={(event) => {
          event.preventDefault();
          void save();
        }}
      >
        <div className="grid grid-cols-2 gap-3">
          <TextField label="Betrag" inputMode="decimal" suffix="€" value={amount} onChange={setAmount} />
          <TextField label={byHand ? "am Beginn des Tages" : "am Ende des Tages"} type="date" value={day} onChange={setDay} />
        </div>
        {error && <p className="text-small text-danger">{error}</p>}
        <p className="text-small text-fg-muted">{byHand ? "Ein Wert von dir. Buchungen ab diesem Tag zählen dazu." : "Ein Wert von dir. Der Stand gegen die Bank rechnet ab diesem Tag."}</p>
      </form>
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
    // Only when it opens (#130): `start` is made anew on every render of the list beside it, and a reload by the intake
    // put back what the owner had typed.
    // oxlint-disable-next-line react-hooks/exhaustive-deps
  }, [open]);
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
        <Segmented
          label="Richtung"
          value={incoming ? "in" : "out"}
          onChange={(value) => {
            setIncoming(value === "in");
            // A category of the other direction would be saved unseen (#130).
            if (category && !categories.some((row) => String(row.id) === category && row.direction === value)) setCategory("");
          }}
          options={[{ value: "out", label: "Ausgabe" }, { value: "in", label: "Einnahme" }]} />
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
