// The two variants of the picture "Zusammenhang" (#73) at real size, for the owner's pick: an invented invoice paid
// through PayPal, with its receipt, its order, the booking, the statement, the account, the party and its tax
// assignment, beside a move between two accounts. Every name and amount is invented.
import { useState } from "react";
import { ChainPicture, ColumnsPicture } from "../joined/Picture";
import type { Card, Line } from "../joined/layout";
import { Segmented } from "../ui";

const card = (key: string, kind: string, name: string, day: string | null = null, amount: string | null = null): Card => ({ key, kind, name, day, amount });
const line = (from: string, to: string, why: string, undoLink: number | null = null, undoMove: number | null = null): Line => ({ from, to, why, undoLink, undoMove });

const invoice = {
  cards: [
    card("document:1", "Rechnung", "Rechnung Beispiel Musik 2026-03", "2026-03-02", "49,99 €"),
    card("booking:7", "Buchung", "PayPal Europe", "2026-03-05", "-49,99 €"),
    card("document:2", "Zahlungsbeleg", "PayPal Beispiel Musik", "2026-03-04", "49,99 €"),
    card("order:4", "Bestellung", "Amazon 123-1234567-1234567", "2026-03-01", "49,99 €"),
    card("party:3", "Partner", "Beispiel Musik"),
    card("tax:5", "Steuer", "Arbeitsmittel"),
    card("document:3", "Kontoauszug", "Kontoauszug Girokonto 2026-03", "2026-03-31"),
    card("account:1", "Konto", "Girokonto"),
  ],
  lines: [
    line("document:1", "booking:7", "Die Buchung des Zahlungsbelegs gehört auch zu seiner Rechnung.", 11),
    line("document:1", "document:2", "Gleicher Betrag, Datum binnen 10 Tagen, und der Name des Verkäufers oder die Bestellnummer."),
    line("document:1", "order:4", "Die Bestellnummer steht in der Rechnung."),
    line("document:1", "party:3", "Der Partner der Buchung oder der Absender des Dokuments."),
    line("document:1", "tax:5", "Du hast es für die Steuer zugeordnet."),
    line("booking:7", "document:3", "Die Buchung steht in diesem Kontoauszug."),
    line("booking:7", "account:1", "Die Buchung ist auf diesem Konto."),
    line("document:2", "booking:7", "Die Rechnungsnummer steht im Verwendungszweck, der Betrag stimmt.", 12),
  ],
};

const move = {
  cards: [
    card("booking:20", "Buchung", "Umbuchung", "2026-03-10", "-500,00 €"),
    card("booking:21", "Buchung", "Umbuchung", "2026-03-10", "500,00 €"),
    card("account:1", "Konto", "Girokonto"),
    card("account:2", "Konto", "Tagesgeld"),
  ],
  lines: [
    line("booking:20", "booking:21", "Die Buchung nennt die IBAN eines eigenen Kontos.", null, 3),
    line("booking:20", "account:1", "Die Buchung ist auf diesem Konto."),
    line("booking:21", "account:2", "Die Buchung ist auf diesem Konto."),
  ],
};

export function JoinedVariants() {
  const [variant, setVariant] = useState<"a" | "b">("a");
  const [example, setExample] = useState<"invoice" | "move" | "alone">("invoice");
  const [opened, setOpened] = useState<string | null>(null);
  const shown = example === "invoice" ? invoice : example === "move" ? move : { cards: [invoice.cards[0] as Card], lines: [] };
  const Picture = variant === "a" ? ChainPicture : ColumnsPicture;
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto px-6 pt-4 pb-8">
      <div className="flex flex-wrap items-center gap-3">
        <Segmented
          label="Variante"
          value={variant}
          onChange={setVariant}
          options={[
            { value: "a", label: "A Kette" },
            { value: "b", label: "B Spalten" },
          ]}
        />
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
      {/* As a section of the detail of a document, about as wide as the column of values at 1440 px. */}
      <section aria-label="Zusammenhang im Detail" className="w-full max-w-[640px] rounded-panel bg-surface p-4 shadow-panel">
        <h3 className="mb-3 text-small font-medium text-fg-muted">Zusammenhang</h3>
        <Picture key={`${variant}-${example}`} cards={shown.cards} lines={shown.lines} onOpen={(card) => setOpened(card.name)} onUndo={() => setOpened("Rückgängig")} />
      </section>
    </div>
  );
}
