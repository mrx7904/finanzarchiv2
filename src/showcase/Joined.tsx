// The picture "Zusammenhang" at the width of its dialog: an invoice paid through PayPal, with its receipt, its order, the
// booking, the statement, the account, the party and its tax assignment, beside a move between two accounts.
import { useState } from "react";
import { ColumnsPicture } from "../joined/Picture";
import type { Card, Line } from "../joined/layout";
import { Segmented } from "../ui";

const card = (key: string, kind: string, name: string, { day = null, amount = null }: { day?: string | null; amount?: string | null } = {}): Card => ({ key, kind, name, day, amount });
const line = (from: string, to: string, why: string, { undoLink = null, undoMove = null }: { undoLink?: number | null; undoMove?: number | null } = {}): Line => ({ from, to, why, undoLink, undoMove });

const invoice = {
  cards: [
    card("document:1", "Rechnung", "Rechnung Beispiel Musik 2026-03", { day: "2026-03-02", amount: "49,99 €" }),
    card("booking:7", "Buchung", "PayPal Europe", { day: "2026-03-05", amount: "-49,99 €" }),
    card("document:2", "Zahlungsbeleg", "PayPal Beispiel Musik", { day: "2026-03-04", amount: "49,99 €" }),
    card("order:4", "Bestellung", "Amazon 123-1234567-1234567", { day: "2026-03-01", amount: "49,99 €" }),
    card("party:3", "Partner", "Beispiel Musik"),
    card("tax:5", "Steuer", "Arbeitsmittel"),
    card("document:3", "Kontoauszug", "Kontoauszug Girokonto 2026-03", { day: "2026-03-31" }),
    card("account:1", "Konto", "Girokonto"),
  ],
  lines: [
    line("document:1", "booking:7", "Die Buchung des Zahlungsbelegs gehört auch zu seiner Rechnung.", { undoLink: 11 }),
    line("document:1", "document:2", "Gleicher Betrag, Datum binnen 10 Tagen, und der Name des Verkäufers oder die Bestellnummer."),
    line("document:1", "order:4", "Die Bestellnummer steht in der Rechnung."),
    line("document:1", "party:3", "Der Partner der Buchung oder der Absender des Dokuments."),
    line("document:1", "tax:5", "Du hast es für die Steuer zugeordnet."),
    line("booking:7", "document:3", "Die Buchung steht in diesem Kontoauszug."),
    line("booking:7", "account:1", "Die Buchung ist auf diesem Konto."),
    line("document:2", "booking:7", "Die Rechnungsnummer steht im Verwendungszweck, der Betrag stimmt.", { undoLink: 12 }),
  ],
};

const move = {
  cards: [
    card("booking:20", "Buchung", "Umbuchung", { day: "2026-03-10", amount: "-500,00 €" }),
    card("booking:21", "Buchung", "Umbuchung", { day: "2026-03-10", amount: "500,00 €" }),
    card("account:1", "Konto", "Girokonto"),
    card("account:2", "Konto", "Tagesgeld"),
  ],
  lines: [
    line("booking:20", "booking:21", "Die Buchung nennt die IBAN eines eigenen Kontos.", { undoMove: 3 }),
    line("booking:20", "account:1", "Die Buchung ist auf diesem Konto."),
    line("booking:21", "account:2", "Die Buchung ist auf diesem Konto."),
  ],
};

export function JoinedVariants() {
  const [example, setExample] = useState<"invoice" | "move" | "alone">("invoice");
  const [opened, setOpened] = useState<string | null>(null);
  const shown = example === "invoice" ? invoice : example === "move" ? move : { cards: [invoice.cards[0] as Card], lines: [] };
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto px-6 pt-4 pb-8">
      <div className="flex flex-wrap items-center gap-3">
        <Segmented
          label="Beispiel"
          value={example}
          onChange={setExample}
          options={[
            { value: "invoice", label: "Rechnung über PayPal" },
            { value: "move", label: "Umbuchung" },
            { value: "alone", label: "Allein" },
          ]}
        />
        {opened && <span className="text-small text-fg-muted">Öffnet {opened}</span>}
      </div>
      {/* As in its dialog, which is as wide as the size "wide" of a dialog (72rem). */}
      <section aria-label="Zusammenhang" className="w-full max-w-[72rem] rounded-panel bg-surface p-5 shadow-panel">
        <ColumnsPicture key={example} cards={shown.cards} lines={shown.lines} onOpen={(chosen) => setOpened(chosen.name)} onUndo={() => setOpened("Rückgängig")} />
      </section>
    </div>
  );
}
