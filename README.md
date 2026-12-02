# Finanzarchiv 2.0

Ein persönliches Finanzarchiv für den eigenen Rechner. Rechnungen, Gehaltsabrechnungen und Kontoauszüge kommen hinein, die App liest sie mit festen Lesern und einer lokalen KI, prüft jeden Wert im Code, verknüpft Belege mit Buchungen und beantwortet Fragen zur Vergangenheit. Nichts aus dem Archiv verlässt den Rechner.

Finanzarchiv 2.0 ist der Neuanfang von Finanzarchiv 1.0 (Electron) auf Basis von **Rust** und **Tauri 2**, für **Windows und macOS**, später auch Linux. Was 1.0 kann und was 2.0 daraus lernt, steht in [`docs/analyse-finanzarchiv-1.0.md`](docs/analyse-finanzarchiv-1.0.md).

## Stand

Version 0.8.3. Die Stufen 1 bis 5 des Konzepts sind gebaut. Was die App kann, nach den Ansichten der Seitenleiste:

- **Start** sagt in einem Satz, was wartet, nennt die nächsten Schritte und zeigt die Tage um heute auf einer Zeitleiste: links den gebuchten Kontostand, rechts den, den die wiederkehrenden Zahlungen erwarten lassen, gestrichelt. Auf einem größeren Bildschirm reicht die Leiste weiter und zeigt Zahlungen, Dokumente und Ausgaben je Tag. Eine Abfrage, die nicht ging, steht als eigener Schritt da.
- **Prüfen** zeigt jede Frage zu einem Dokument mit der markierten Stelle auf ihrer Seite, nach Gründen oder der Reihe nach, mit Fokus und Tasten. Dort fragt das Archiv auch, welche Buchung ein Dokument bezahlt hat (auch wenn der Betrag um eine Gebühr abweicht), ob ein Beleg zu einer Rechnung mit anderem Betrag gehört, welches Datum ein Dokument ohne Datum hat (auch ein Vertrag oder ein Lieferschein, mit dem Tag der Mail als Vorschlag) und ob eine lange überfällige Rechnung von jemand anderem bezahlt wurde, dem du Geld überwiesen hast. Nennt eine Rechnung eine Kreditkarte als Zahlart, fragt es, ob sie in der nächsten Kreditkartenabrechnung steckt, und nimmt bei „Ja“ nur ihren Betrag daraus. Liegt eine Buchung mit genau dem Betrag bis zu 14 Tage vor dem Rechnungsdatum, fragt es danach. Gefragt wird nur, wo ein Mensch entscheiden müsste: Gibt es genau eine solche Buchung oder genau eine nahe am Betrag, gehört sie dem Absender des Dokuments und passt kein anderes Dokument zu ihr, ordnet das Archiv sie selbst zu, mit „Warum?“ und „Rückgängig“. Eine Buchung eines anderen Händlers, die nur zufällig nahe am Betrag liegt, ist keine Frage, ein Paar aus Rechnung und Beleg wird einmal gefragt, und ein PayPal-Beleg, der einen Betrag nur autorisiert, fragt nichts. Ein Bruttobetrag, den nur das Modell oder das Seitenbild gelesen hat, gilt, wenn er im Text in der Zeile des Gesamtbetrags steht, fehlendes Netto oder fehlende Steuer hält ein Dokument mit sicherem Bruttobetrag nicht auf, und eine Mail ganz ohne Betrag wird ohne Bruttobetrag abgelegt. Eine Rechnung oder ein Beleg aus einer Mail mit einem Datum, das nicht zur Mail passt (mehr als drei Jahre davor oder mehr als drei Tage danach), wird nicht von selbst abgelegt: das Archiv fragt nach dem Datum und schlägt die Daten aus dem Text und den Tag der Mail vor.
- **Dokumente** listet alle Dokumente mit einer Suche im Text der Seiten, nach Absender, Nummer und Betrag, mit Filtern (auch offene und überfällige Rechnungen), Zeitraum und Reihenfolge, zeigt die Seiten untereinander wie ein PDF-Leser (Mausrad, Strg mit dem Mausrad zoomt, eine vergrößerte Seite lässt sich ziehen) und die gelesenen Werte, die sich dort ändern und ergänzen lassen, ebenso die Art des Dokuments. Eine offene oder überfällige Rechnung, die jemand anderes für dich bezahlt hat, markierst du mit „Von jemand anderem bezahlt …“: du wählst die Person und hakst deine Überweisungen an sie an, die Rechnung gilt dann als „bezahlt von …“ mit deinem Anteil, mit „Warum?“ und „Rückgängig“. Eine Rechnung, die du über ein Konto bezahlt hast, von dem das Archiv keine Auszüge hat, markierst du mit „Bezahlt über ein Konto ohne Auszüge“: sie gilt als bezahlt, ihr Betrag zählt in den Auswertungen als deine Ausgabe am Rechnungsdatum, ebenfalls mit „Warum?“ und „Rückgängig“. Von selbst erkennt das Archiv, dass ein PayPal-Beleg aus dem PayPal-Guthaben bezahlt wurde und deshalb keine Bankbuchung braucht, dass eine Rechnung in zwei oder drei Teilen bezahlt wurde (eine Fahrt und ihr Trinkgeld), dass eine Rechnung mit Zahlart Karte keine PayPal-Buchung nimmt und umgekehrt, und dass eine Gutschrift keine offene Rechnung ist, sondern zu der Buchung gehört, die ihr Geld aufs Konto gebracht hat („erstattet am …“). Von zwei Rechnungen desselben Absenders und Betrags bekommt die Buchung die, deren Datum näher liegt. Eine PayPal-Buchung mit „Ihr Einkauf bei …“ gehört nur zu einem Beleg dieses Händlers, eine Rechnung über eine Fahrt samt Trinkgeld nimmt beide Buchungen, und Beleg und Rechnung mit derselben Bestellnummer gehören zusammen, auch wenn ihr Betrag um einen Cent abweicht. Eine Rechnung ohne Zahlart, die ein Bestelldatum nennt oder älter als 30 Tage ist, fragt in Prüfen nach der Kreditkartenabrechnung, die sie bezahlt haben kann. Ein Kontoauszug als CSV steht dort als Tabelle: Konto, Zeitraum und Saldo, darunter die Buchungen mit Betrag und Saldo, und ein Klick führt zur Buchung; dieselbe Tabelle zeigt „Auszug zeigen“ an einer Buchung aus diesem Auszug. Auf einem großen Bildschirm wird die Liste zur Tabelle, ein Klick auf einen Wert zeigt seine Stelle auf der Seite, und daneben stehen, was zusammengehört, die anderen Dokumente des Absenders mit ihren Beträgen und der Text der Seite; ganz breit zwei Seiten nebeneinander. Unter „Zusammenhang“ zeigt ein Bild, was das Archiv mit dem Dokument verknüpft hat, etwa Zahlungsbeleg, Bestellung, Buchung, Kontoauszug und Partner, mit dem Grund jeder Verknüpfung und „Rückgängig“. Dasselbe Bild steht an jeder Buchung. Ein wartendes Dokument führt mit „Zur Frage“ nach Prüfen. Mit Strg oder Umschalt lassen sich mehrere wählen und zusammen löschen, für die Steuer zuordnen oder in der Art ändern, Enter öffnet ein Dokument im Programm des Systems. Alle Tasten stehen unter Einstellungen › Über. Darunter liegen die Bestellungen. Dateien und Ordner kommen per Dialog, durch Ziehen ins Fenster, aus überwachten Ordnern (die nur übernehmen, was das Archiv lesen kann, und zählen, was sie auslassen), dem Download-Ordner und Gmail (nur lesend).
- **Konten** zeigt jedes Konto als Reihe von Monaten: stimmt mit der Bank, weicht ab, fehlt oder ohne Auszüge, darüber die Endstände der Auszüge; daneben die Auszüge des gewählten Kontos, auf größeren Bildschirmen auch, was den Konten fehlt, warum ein Auszug nicht stimmt und was zwischen den eigenen Konten floss. Jedes Konto hat eine Art (Girokonto, Tagesgeld oder Sparkonto, Kreditkarte, Geschäftsanteile, Depot, Bargeld, Anderes) und sagt, welche Kontoauszüge es erwartet: wie die Auszüge, monatlich, vierteljährlich, jährlich oder keine („Kontoart …“). Ein Monat fehlt nur dort, wo das Konto einen Auszug erwartet. Ein Depot lässt sich von Hand führen: Einzahlungen vom Girokonto sind Umbuchungen und keine Ausgaben („Umbuchung nach …“, mit „Künftig immer“ auch für jede spätere Rate), den Wert trägst du mit „Wert am …“ ein, und das Depot zählt mit diesem Wert in der Summe aller Konten. Es zeigt jedes Konto gegen den Stand der Bank, die Umsätze mit Suche (auch nach Betrag), Kategorie, Zeitraum, Richtung und Beleg, die wiederkehrenden Zahlungen. Auf einem großen Bildschirm stehen die Monate nebeneinander, drei bis sechs, darüber eine Leiste der Tage, und „Früher“ und „Später“ blättern um einen Monat. Ein Sprung aus dem Chat, den Steuern oder einem Dokument führt zu genau der einen Buchung. Bargeld und andere Konten ohne Kontoauszug legst du selbst an, buchst von Hand und entfernst sie wieder; Geld von der Bank dorthin ist eine Umbuchung an ihrer Buchung. Überschneiden sich zwei Auszüge eines Kontos, ob PDF oder CSV, zählt jede Buchung der gemeinsamen Tage einmal, und zwar die des neueren Auszugs.
- **Auswertungen** zeigt Einnahmen und Ausgaben, Kategorien, Empfänger und Zahler, Gehalt, Salden und Spartipps eines Jahres, mit dem Vergleich zum selben Zeitraum des Vorjahrs. Was du jemandem für eine Rechnung überwiesen hast, die er für dich bezahlt hat, zählt in der Kategorie der Rechnung, nicht der Person. Das Jahr steht in einer Auswahl oben rechts, der Schalter „Zeitraum“ daneben macht daraus die Monate von einem bis zu einem anderen, verglichen mit ebenso vielen Monaten direkt davor. Ein größerer Bildschirm zeigt mehr: die Wochen, Kategorie mal Monat, den Weg vom Kontostand zum Kontostand, den Kontostand jedes Tages und auf einem breiten 5K-Bildschirm fünf Jahre nebeneinander. Jede Zahl führt zu ihren Buchungen. Jeder Balken, jedes Feld und jeder Punkt eines Diagramms nennt beim Darüberfahren und mit der Tastatur seinen Betrag und den Vergleich dazu, etwa den Anteil an seinem Monat oder die Änderung seit der Woche davor. Darunter liegen die Seiten „Gehalt“ (jeder Betrag jeden Monats) und „Spartipps“ (mit Ausblenden und Rückgängig).
- **Steuern** sammelt, was im Steuerjahr zählt, nach Formular und Abschnitt, und schreibt zu jedem Beleg aus, wie er zählt: Betrag, Erstattung, Anteil oder Lohnanteil, dazu die zwei Pauschalen aus dem Steuerprofil. Auf größeren Bildschirmen stehen alle Abschnitte untereinander neben dem Beleg mit markiertem Betrag, den Monaten der Zahlung und den Hinweisen, ganz groß auch dieselben Belege nach dem Tag der Zahlung und das Jahr neben dem nächsten. Es exportiert ein Jahr als Tabelle mit allen Belegen in einen Ordner. Dokumente und Umsätze lassen sich als Tabelle exportieren, so wie die Filter sie zeigen.
- **Chat** beantwortet Fragen über das Archiv mit einem lokalen Modell, wahlweise nur für ein Jahr. Jede Antwort zeigt, wo sie nachgeschlagen hat, ihre Quellen stehen als Marken im Satz, und wo sie über Buchungen rechnet, öffnet sich eine Aufstellung mit Monaten und Buchungen, die der Kern selbst rechnet. Chats lassen sich durchsuchen, anheften und umbenennen.
- **Einstellungen** sind schlichte Einstellungen in der Art der Systemeinstellungen: links die zehn Seiten in drei Gruppen, rechts die gewählte Seite als Abschnitte aus Zeilen, jede mit einem kurzen Namen und ihrem Bedienelement. Sie verwalten Ordner, Postfächer, das Modell (Auswahl der installierten Modelle, Arbeiter, Hilfe ohne Ollama), Namen, Kategorien und Partner (je eine Liste mit dem Editor des gewählten Eintrags daneben, bei Partnern mit Schreibweisen, Zusammenführen, Abtrennen und Rückgängig), das Archiv (mit „Protokoll im Ordner zeigen“, dem Papierkorb und der letzten Sicherung), den Hintergrund (mit dem Computer starten, beim Schließen in der Menü- oder Taskleiste weiterlaufen, beides aus, bis du es einschaltest) und die Darstellung. Zahlen und Auswertungen stehen dort nicht. Was in Ordnung ist, steht als graues Wort in seiner Zeile („wird beobachtet“, „verbunden“, „bereit“). Ein Problem trägt den roten Punkt an seiner Seite und in seiner Zeile, und oben auf der Seite steht eine Zeile mit dem Knopf, der es behebt. Ein Ordner, ein Postfach und eine Kategorie kommen über den Knopf in der Leiste dazu. Die Abschnitte stehen untereinander in der Mitte, auf größeren Bildschirmen in einer breiteren Spalte, Kategorien und Partner als Liste mit dem Editor daneben.

Die App läuft in einer Instanz, schreibt ein Protokoll ohne Werte des Archivs neben das Archiv, darin auch, wie lange die Schritte einer Mailrunde und des Eingangs dauerten, und schließt die Archivdatei beim Beenden ganz ab. Eine Mail, zu der das Modell keine Antwort gibt, hält die Runde durch ein Postfach nicht auf: sie wartet allein und wird nach drei Runden mit ihrem Grund abgelegt. Ein Dokument, bei dem das Modell dreimal nicht rechtzeitig antwortet, wartet in „Prüfen“ mit den Werten, die der Code gelesen hat. Ein Fehler des Kerns steht dort, wo man gehandelt hat.

Unter Windows ist alles gebaut und getestet, gesehen im Fenster noch nicht jede Änderung nach 0.7.0. Auf dem Mac läuft die Prüfung nicht durchgehend (#83) und das Release liest keine PDFs (#82). Offen sind die Blöcke „After the first look“, „The first look on the Mac“ und „Asked by the owner after the first look on the Mac“ in [`issues/README.md`](issues/README.md).

- Konzept: [`spec/concept.md`](spec/concept.md)
- Anforderungen: [`spec/requirements.md`](spec/requirements.md)
- Issues und Status: [`issues/README.md`](issues/README.md)
- Entscheidungen: [`knowledge/`](knowledge/)

## Aufbau

| Teil | Technik |
|---|---|
| Kern | Rust: Datenbank, Dokumente, Lesen, Prüfen, Zuordnen, Geld |
| Oberfläche | React mit TypeScript und Tailwind im Fenster des Systems (Tauri 2) |
| Archiv | eine SQLite-Datei und ein Ordner mit den unveränderten Originalen |
| KI | lokal über Ollama |

Geprüft wird lokal mit `node scripts/check.mjs`. GitHub Actions wird nicht verwendet, Releases werden auf dem jeweiligen Rechner gebaut.

## Selbst bauen und entwickeln

Voraussetzungen:

- Node 24 oder neuer
- Rust über [rustup](https://rustup.rs). Die passende Version aus `rust-toolchain.toml` lädt rustup beim ersten Aufruf selbst
- Windows: in Visual Studio oder den Build Tools die Arbeitsauslastung „Desktopentwicklung mit C++“. WebView2 ist in Windows 11 enthalten
- macOS: die Xcode-Befehlszeilenwerkzeuge (`xcode-select --install`)

Befehle:

| Befehl | Wirkung |
|---|---|
| `npm install` | lädt die Pakete der Oberfläche |
| `node scripts/fetch-pdfium.mjs` | lädt PDFium, die PDF-Bibliothek, für dieses System und prüft ihre Prüfsumme. Die Prüfung ruft es selbst auf |
| `npm run tauri dev` | startet die App mit Neuladen bei Änderungen |
| `npm run tauri build` | baut die App für dieses System |
| `node scripts/release.mjs` | prüft, baut den Installer dieses Systems und nennt seine Größe |
| `node scripts/release.mjs --upload` | dasselbe, danach lädt es den Installer in den Release-Entwurf der Version auf GitHub. Veröffentlicht wird der Entwurf von Hand |
| `npm run corpus` | schreibt den erfundenen Testkorpus in `fixtures/synthetic/` neu |
| `npm run measure` | misst die Leser am Testkorpus und, mit `CORPUS_PRIVATE`, an den eigenen Dokumenten |
| `npm run measure -- --reader timing --log <finanzarchiv.log>` | summiert die Zeitzeilen des Protokolls: wie oft und wie lange jeder Schritt einer Mailrunde und des Eingangs lief, Zeit je Mail, Wartezeiten auf Modell und Archiv |
| `npm run measure -- --reader waiting --archive <Kopie>` | zählt in einer Kopie des Archivs, was in „Prüfen“ wartet, nach Grund und Quelle |
| `node scripts/check.mjs` | alle Prüfungen: Links, Anforderungen und Issues, Datenschutz, Rust (fmt, clippy, Tests), TypeScript (Typen, Lint, Tests) |
| `node scripts/check.mjs --self-test` | zeigt, dass jede Prüfung bei einem eingebauten Fehler anschlägt |

## Installieren

Unter Windows installiert `Finanzarchiv 2_<Version>_x64-setup.exe` die App für den angemeldeten Benutzer nach `%LOCALAPPDATA%\Finanzarchiv 2`, ohne Administratorrechte. Finanzarchiv 2 liegt neben Finanzarchiv 1.0 und hat einen eigenen Datenordner (`%APPDATA%\de.mrx7904.finanzarchiv2`). Für den Mac baut `node scripts/release.mjs` auf dem Mac ein dmg, ohne Apple-Entwicklerkonto nur ad hoc signiert: Beim ersten Öffnen fragt macOS nach, unter Systemeinstellungen › Datenschutz und Sicherheit lässt es sich „Dennoch öffnen“.

Was macOS danach fragt:

- **Beim ersten Start:** ob Finanzarchiv auf den Ordner Dokumente zugreifen darf, denn dort liegt der Eingang. Mit „Downloads beobachten“ dieselbe Frage für die Downloads. Wer ablehnt, sieht in Einstellungen › Ordner, dass macOS den Zugriff nicht erlaubt, und den Weg zu Systemeinstellungen › Datenschutz & Sicherheit › Dateien und Ordner; danach „Erneut prüfen“.
- **Beim ersten Abruf eines Postfachs:** ob Finanzarchiv das App-Passwort aus dem Schlüsselbund lesen darf. „Immer erlauben“ beantwortet die Frage für diese Version.
- **Nach einem Update:** Weil die App ad hoc signiert ist, kann macOS beides noch einmal fragen; Finanzarchiv 1.0 fragte so nach jedem Update nach dem Schlüsselbund. Ob eine eigene Signatur das ändert, wird gemessen, und die Signatur wählt der Eigentümer (#79).

## Datenschutz

Dieses Repository ist öffentlich. Es enthält keine echten Dokumente, Beträge, Namen oder Kontonummern. Alle Testdaten sind erfunden und werden erzeugt. Die Prüfung im Repository schlägt fehl, wenn etwas wie eine IBAN, eine Mailadresse oder ein persönlicher Pfad auftaucht.

## Rechte

Keine Lizenz. Der Quelltext ist öffentlich lesbar, alle Rechte bleiben beim Autor. Eine Weiterverwendung braucht seine Erlaubnis.
