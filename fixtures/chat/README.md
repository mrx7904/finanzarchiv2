# Korpus des Chats

Alles in diesem Ordner ist erfunden: der Haushalt, die Zahlungspartner, der Arbeitgeber, die Bank, die Rechnungsnummern, die Beträge und die IBANs. Die IBANs haben nur eine gültige Prüfsumme, damit ein Leser sie als IBAN erkennt. Kein Dokument stammt aus einem echten Archiv.

Der Chat wird an diesem Korpus gemessen. Er wird immer am selben Tag gefragt, dem **14.04.2025** (`corpus.json`), damit derselbe Korpus in jedem Jahr dasselbe misst. Die Jahre 2023 und 2024 sind ganz, 2025 läuft bis Ende März.

| Ordner oder Datei | Inhalt |
|---|---|
| `kontoauszuege/` | 54 Kontoauszüge im Aufbau A, je einer im Monat von Januar 2023 bis März 2025 für zwei Konten: `kontoauszug-girokonto-JJJJ-MM` und `kontoauszug-tagesgeld-JJJJ-MM` |
| `gehalt/` | 27 Gehaltsabrechnungen, Januar 2023 bis März 2025, im November mit Weihnachtsgeld |
| `rechnungen/` | 30 Rechnungen von 2023 bis April 2025 |
| `categories.json` | jeder Zahlungspartner mit seiner Kategorie |
| `accounts.json` | die beiden Konten mit ihrer IBAN und ihrem Namen |
| `taxes.json` | zwei Steuerzuordnungen |
| `corpus.json` | Startwert und Stichtag |

Neben jeder PDF liegt eine JSON-Datei mit den richtigen Werten, so wie sie gedruckt sind, und den Beträgen in Cent. Ein Kontoauszug nennt sein Konto (`account`), Anfangs- und Endstand (`cents.opening`, `cents.closing`) und jede Buchung mit Tag (`date`), Zahlungspartner (`party`), Vorgang (`kind`), Verwendungszweck (`purpose`), Betrag in Cent (`cents`, negativ für Geld hinaus) und ob sie eine Umbuchung zwischen den eigenen Konten ist (`move`). Eine Rechnung nennt Absender, Nummer, Rechnungsdatum, Fälligkeit, Netto, Umsatzsteuer und Brutto. Eine Gehaltsabrechnung nennt Monat, Brutto, Netto und die Abzüge.

## Erzeugen und messen

```powershell
npm run corpus:chat
npm run measure:chat -- --model qwen3.5:4b --part 1/2
npm run measure:chat -- --model qwen3.5:4b --set fixtures/chat/held-out.json
```

`npm run corpus:chat` schreibt den Korpus mit dem Startwert 2025 neu. Derselbe Startwert ergibt dieselben Dateien, ein Test prüft das. `npm run measure:chat` liest den Korpus in ein eigenes Archiv, wie die App ihn liest, setzt die Kategorien aus `categories.json`, die Namen der Konten und die Steuerzuordnungen, prüft das Archiv gegen die Wahrheiten und fragt dann den Chat. Weicht das Archiv ab, bricht die Messung ab.

## Wie gezählt wird

So rechnet die App, und so sind die Werte zu rechnen, die eine Frage an diesen Korpus erwartet.

- **Beträge** stehen in Cent. Ausgaben werden als positive Summe genannt.
- **Umbuchungen** zwischen den eigenen Konten sind weder Einnahme noch Ausgabe. Es sind die Buchungen mit `"move": true`, ihr Zahlungspartner heißt „Eigenes Girokonto“ oder „Eigenes Tagesgeld“. Jeden Monat am 2. gehen 200,00 € vom Girokonto auf das Tagesgeld, im August 2024 einmal 1.000,00 € zurück.
- **Kategorien** stehen in `categories.json`. Jede Buchung zählt in der Kategorie ihres Zahlungspartners. „Gehalt und Lohn“ und „Zinsen und Erträge“ sind Kategorien der Einnahmen, alle anderen in der Datei sind Kategorien der Ausgaben.
- **Eine Erstattung** ist Geld herein von einem Zahlungspartner mit einer Kategorie der Ausgaben. Sie ist keine Einnahme, sie mindert die Ausgaben dieser Kategorie in dem Monat, in dem sie gebucht ist. So kann eine Kategorie in einem Monat unter null liegen.
- **Ein Zahlungspartner** ist sein Name, so wie er in `categories.json` steht. Die App lässt eine Rechtsform wie „GmbH“ weg. Zwei Partner mit demselben ersten Wort sind zwei Partner.
- **Die Konten** heißen „Girokonto“ und „Tagesgeld“ (`accounts.json`). Der Stand aller Konten am Ende eines Tages ist die Summe der Stände beider Konten nach der letzten Buchung bis zu diesem Tag, ausgehend vom Anfangsstand des ersten Auszugs jedes Kontos.
- **Ein Monat, ein Quartal, ein Jahr** sind die Tage der Buchungen (`date`) darin, beide Enden eingeschlossen. Nach dem Stichtag gibt es keine Buchung.
- **Eine Rechnung** ist bezahlt, wenn eine Buchung an ihren Absender über ihren Bruttobetrag ihre Nummer im Verwendungszweck trägt. Eine unbezahlte Rechnung ist offen, wenn sie am Stichtag oder später fällig ist, und überfällig, wenn sie vorher fällig war.
- **Das Gehalt** ist das Netto der Gehaltsabrechnung. Es kommt am 28. jedes Monats auf das Girokonto.
- **Die Steuer** sammelt, was `taxes.json` zuordnet. Bei einer Handwerkerleistung zählt nur der Arbeitslohn (`labour_cents`), bei Fachliteratur der ganze Betrag.
