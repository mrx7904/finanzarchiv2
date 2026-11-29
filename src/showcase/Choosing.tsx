// The two variants of the field that chooses from a list (#74), for the owner to pick from at real size, in light and
// dark through the switch of the showcase: "Menü", the rows of the menu with a check mark in front, and "Gefüllt", the
// chosen row filled with the accent. Each shows the field closed and working, the list open with a line, a group title,
// counts and a disabled entry, and a list of 40 entries that scrolls inside. Invented data only.
import { useState } from "react";
import { ChoiceRows, ChooseField, type ChoiceOption, type ChooseLook } from "../ui";

const states: ChoiceOption[] = [
  { value: "", label: "Jeder Zustand" },
  { divider: true },
  { value: "pruefen", label: "prüfen", count: 12 },
  { value: "doppelt", label: "doppelt?", count: 2 },
  { value: "gelesen", label: "gelesen", count: 1284 },
  { value: "bestaetigt", label: "bestätigt", count: 306 },
  { value: "leer", label: "läuft", count: 0, disabled: true },
  { divider: true },
  { value: "hide", label: "Zustand ausblenden" },
];

const categories: ChoiceOption[] = [
  { value: "", label: "Keine Kategorie" },
  { group: "Ausgaben" },
  ...["Lebensmittel", "Miete und Wohnen", "Strom und Heizung", "Auto und Tanken", "Abos und Medien", "Restaurant und Café", "Versicherungen", "Gesundheit", "Kleidung", "Reisen", "Geschenke", "Haushalt", "Garten", "Bildung", "Spenden", "Gebühren", "Steuern", "Telefon und Internet", "Sport", "Hobby"].map((label) => ({ value: label, label })),
  { group: "Einnahmen" },
  ...["Gehalt", "Erstattung", "Zinsen", "Verkauf", "Geschenk erhalten", "Miete erhalten", "Bonus", "Kindergeld", "Rente", "Dividende", "Rückzahlung", "Sonstiges", "Nebenjob", "Steuererstattung", "Prämie", "Gutschrift", "Kaution zurück", "Pfand", "Cashback"].map((label) => ({ value: `in:${label}`, label })),
];

function Variant({ look, title }: { look: ChooseLook; title: string }) {
  const [state, setState] = useState("pruefen");
  const [category, setCategory] = useState("Strom und Heizung");
  return (
    <section aria-label={title} className="flex min-w-0 flex-col gap-4 rounded-panel bg-surface p-4 shadow-panel">
      <span className="text-heading font-semibold">{title}</span>
      <div className="grid grid-cols-2 gap-3">
        <ChooseField label="Zustand" value={state} onChange={setState} options={states} look={look} />
        <ChooseField label="Kategorie" value={category} onChange={setCategory} options={categories} look={look} />
      </div>
      <span className="text-small text-fg-muted">Offen, mit Linie, Zahlen und einem Eintrag, der nicht geht</span>
      <div role="presentation" className="w-64 rounded-panel bg-raised p-1 text-fg shadow-raised">
        <ChoiceRows id={`${look}-states`} options={states} value={state} active={3} look={look} />
      </div>
      <span className="text-small text-fg-muted">40 Einträge, scrollt ab 320 px</span>
      <div role="presentation" className="max-h-80 w-64 overflow-y-auto rounded-panel bg-raised p-1 text-fg shadow-raised">
        <ChoiceRows id={`${look}-categories`} options={categories} value={category} active={-1} look={look} />
      </div>
    </section>
  );
}

export function ChoosingVariants() {
  return (
    <div className="grid min-h-0 flex-1 grid-cols-2 gap-4 overflow-y-auto px-6 pt-4 pb-6">
      <Variant look="menu" title="Variante 1 · Menü" />
      <Variant look="filled" title="Variante 2 · Gefüllt" />
    </div>
  );
}
