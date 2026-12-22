# Finanzarchiv 2.0

Ein persönliches Finanzarchiv für den eigenen Rechner. Rechnungen, Gehaltsabrechnungen und Kontoauszüge kommen hinein, die App liest sie, prüft jeden Wert, verknüpft Belege mit Buchungen und beantwortet Fragen dazu. Nichts aus dem Archiv verlässt den Rechner.

Gebaut mit **Rust** und **Tauri 2** für **Windows und macOS**. Der Vorgänger war Finanzarchiv 1.0 (Electron), was daraus gelernt wurde, steht in [`docs/analyse-finanzarchiv-1.0.md`](docs/analyse-finanzarchiv-1.0.md).

## Stand

Version 0.11.0. Auf dem Mac gebaut, unter Windows steht der Bau dieser Version noch aus. Den Stand jedes Punkts nennt [`issues/README.md`](issues/README.md).

| Ansicht | Wofür |
|---|---|
| **Start** | Was wartet, die nächsten Schritte, und der Kontostand der Tage um heute: gebucht bis zum letzten Auszug, danach erwartet als Spanne, mit den fälligen Zahlungen und der nächsten Gehaltsabrechnung |
| **Prüfen** | Die Fragen, die nur ein Mensch entscheiden kann, jede mit der markierten Stelle im Dokument. Enter sagt Ja, N sagt Nein, und jede Antwort bekommt ihren Stempel. Alles Sichere legt das Archiv selbst ab, mit „Warum?“ und „Rückgängig“ |
| **Dokumente** | Alle Dokumente mit Suche und Filtern, die Seiten wie in einem PDF-Leser, die gelesenen Werte zum Ändern, und was zusammengehört: Beleg, Rechnung, Buchung, Bestellung |
| **Konten** | Jedes Konto gegen den Stand der Bank, Monat für Monat, dazu die Umsätze, die wiederkehrenden Zahlungen und die Umbuchungen zwischen eigenen Konten. Ein Depot ohne Auszüge schlägt die Buchungen vor, die hineingingen („Einzahlung?“), und führt seine Werte mit ihrem Tag, jeder änderbar, dazu die Wertänderung seit dem ersten Wert |
| **Auswertungen** | Einnahmen und Ausgaben eines Jahres oder Zeitraums nach Kategorie und Empfänger, mit Vorjahr, Gehalt, Salden und Spartipps. Jede Zahl führt zu ihren Buchungen |
| **Steuern** | Was im Steuerjahr zählt, nach Formular und Abschnitt, mit dem Rechenweg je Beleg und dem Export als Tabelle. Alle Belege eines Absenders in einem Zeitraum auf einmal, als Regel, die spätere Belege selbst zuordnet, mit „Warum?“ und „Rückgängig“ |
| **Chat** | Fragen an das Archiv, beantwortet von einem lokalen Modell: einzelne Zahlen über jeden Zeitraum von einem Monat bis zu einem Monat, ein Quartal, „seit März“ oder alle Jahre, zwei Zeiträume im Vergleich, der Verlauf über die Monate, die größten Ausgaben oder Einnahmen, Buchungen nach Betrag, Konto, Kategorie und Richtung mit Anzahl, Summe und erstem und letztem Tag, die Summe der laufenden Zahlungen und der offenen Rechnungen, der Kontostand an einem Tag, ein Dokument mit seinen Werten und seinem Text, Sparhinweise, Umbuchungen und Depot. Nachfragen bauen auf dem auf, was die Frage davor gefunden hat; mehrere Werte stehen als Liste oder Tabelle, und um Rat Gefragtes lehnt der Chat in einem Satz ab. Mit Quellen und einer nachgerechneten Aufstellung. Während das Modell arbeitet, zeigt der Chat seinen Weg zur Antwort: ob das Modell lädt, was es denkt, jede Abfrage mit dem, was sie fand, bis zu den einzelnen Buchungen, und die Antwort, während sie entsteht. Ein Betrag sieht erst geprüft aus, wenn er geprüft ist. Der Weg bleibt bei der Antwort und steht beim Wiederöffnen des Chats gleich da. Eine laufende Frage hält der Knopf des Feldes oder Esc an. Der Chat kann unter „Modell“ ein eigenes Modell bekommen, sonst fragt er das Modell zum Lesen. Jede Antwort nennt das Modell, das sie schrieb. Passt ein Wort zu einer Kategorie und zu einem Empfänger, nennt der Chat beides. Passt ein Wort auf mehrere Partner, Kategorien, Konten oder Dokumente mit deutlich verschiedenen Ergebnissen, fragt der Chat zurück: eine oder mehrere Antworten zum Wählen, jede mit dem, was sie enthält, und ein Feld „Andere“. Sonst nennt er die Lesart, die er genommen hat, etwa Sommer als Juni bis August oder eine Frage ohne Jahr als das laufende Jahr, und bietet die anderen mit einem Klick an. Gibt es etwas nicht, sagt er das als Tatsache, und eine Anzahl oder ein Minus, das keine Abfrage nannte, lässt er nicht stehen. Zwei Sätze von Fragen messen ihn an einem festen Tag: einer aus dem Testkorpus und einer, den jemand ohne Kenntnis der Abfragen geschrieben hat und der nie zum Nachbessern dient. Mit `qwen3.5:4b` auf einem Mac mit 8 GB beantwortet er davon 60 von 69 und 31 von 33 richtig, vor dem Ausbau der Abfragen waren es beim zweiten Satz 17; mit `gemma4:12b-it-qat` auf einem PC mit 16 GB 63 von 69 und 29 von 33, vorher 21. Unter dem Feld wählst du, wie viel der Chat sagt: Passend, Knapp, Ausführlich oder Gründlich (langsam). Knapp nennt den Wert, Ausführlich ordnet ihn in ein paar Sätzen ein, Gründlich denkt vorher nach, und Passend wählt je Frage zwischen Knapp und Ausführlich. Jede spätere Änderung am Chat wird an beiden Sätzen gemessen |
| **Einstellungen** | Ordner, Postfächer, Modell, Namen, Kategorien, Partner, Archiv und Sicherungen, Hintergrund, Darstellung |

Dokumente kommen per Dialog, durch Ziehen ins Fenster, aus beobachteten Ordnern und aus Gmail (nur lesend). Liegt eine Datei eines beobachteten Ordners nur in iCloud, lädt die App sie selbst und zeigt in **Einstellungen**, wie viele noch fehlen. Die App kann im Hintergrund weiterlaufen und sichert das Archiv täglich.

Jede Änderung am Inhalt des Archivs wird mit Zeitpunkt und Urheber festgehalten: du im Fenster, eine Regel der App oder der Chat auf deinen Satz. Was du oder der Chat ändern, steht dort mit vorher und nachher. Bei einer Regel der App und bei dem, was über das Archiv hinausreicht (Löschen, Ordner, Postfächer), steht nur, was berührt wurde. Die Einstellungen der App selbst, etwa das Modell, gehören nicht dazu. Eine Buchung, ein Dokument und die Werte eines Depots nennen ihre letzte Änderung, mit „Rückgängig“, wo sie sich ganz zurücknehmen lässt. Ändert ein Klick nichts, sagt die App das, statt still „ok“ zu melden.

Mehr dazu:

- Konzept: [`spec/concept.md`](spec/concept.md)
- Anforderungen: [`spec/requirements.md`](spec/requirements.md)
- Issues und Status: [`issues/README.md`](issues/README.md)
- Entscheidungen und ihre Gründe: [`knowledge/`](knowledge/)

## Aufbau

| Teil | Technik |
|---|---|
| Kern | Rust: Datenbank, Dokumente, Lesen, Prüfen, Zuordnen, Geld |
| Oberfläche | React mit TypeScript und Tailwind im Fenster des Systems (Tauri 2) |
| Archiv | eine SQLite-Datei und ein Ordner mit den unveränderten Originalen |
| KI | lokal über Ollama |

## Installieren

- **Windows:** `Finanzarchiv 2_<Version>_x64-setup.exe` installiert für den angemeldeten Benutzer nach `%LOCALAPPDATA%\Finanzarchiv 2`, ohne Administratorrechte. Die Daten liegen in `%APPDATA%\de.mrx7904.finanzarchiv2`.
- **macOS:** `node scripts/release.mjs` baut auf dem Mac ein dmg. macOS fragt beim ersten Start nach dem Ordner Dokumente und beim ersten Abruf eines Postfachs nach dem Schlüsselbund, nach einem Update unter Umständen noch einmal.

## Entwickeln

Voraussetzungen: Node 24 oder neuer, Rust über [rustup](https://rustup.rs), unter Windows die Arbeitsauslastung „Desktopentwicklung mit C++“ von Visual Studio, unter macOS die Xcode-Befehlszeilenwerkzeuge.

| Befehl | Wirkung |
|---|---|
| `npm install` | lädt die Pakete der Oberfläche |
| `npm run tauri dev` | startet die App mit Neuladen bei Änderungen |
| `node scripts/check.mjs` | alle Prüfungen: Links, Anforderungen, Datenschutz, Rust und TypeScript |
| `node scripts/release.mjs` | prüft und baut den Installer dieses Systems, mit `--upload` lädt es ihn in den Release-Entwurf auf GitHub |
| `npm run measure` | misst die Leser am erfundenen Testkorpus |

Geprüft und gebaut wird lokal, GitHub Actions wird nicht verwendet ([`knowledge/decision-local-builds.md`](knowledge/decision-local-builds.md)).

## Datenschutz

Dieses Repository ist öffentlich. Es enthält keine echten Dokumente, Beträge, Namen oder Kontonummern, alle Testdaten sind erfunden. Die Prüfung schlägt fehl, wenn etwas wie eine IBAN, eine Mailadresse oder ein persönlicher Pfad auftaucht.

## Rechte

Keine Lizenz. Der Quelltext ist öffentlich lesbar, alle Rechte bleiben beim Autor. Eine Weiterverwendung braucht seine Erlaubnis.
