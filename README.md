# Finanzarchiv 2.0

Ein persönliches Finanzarchiv für den eigenen Rechner. Rechnungen, Gehaltsabrechnungen und Kontoauszüge kommen hinein, die App liest sie mit festen Lesern und einer lokalen KI, prüft jeden Wert im Code, verknüpft Belege mit Buchungen und beantwortet Fragen zur Vergangenheit. Nichts aus dem Archiv verlässt den Rechner.

Finanzarchiv 2.0 ist der Neuanfang von Finanzarchiv 1.0 (Electron) auf Basis von **Rust** und **Tauri 2**, für **Windows und macOS**, später auch Linux. Was 1.0 kann und was 2.0 daraus lernt, steht in [`docs/analyse-finanzarchiv-1.0.md`](docs/analyse-finanzarchiv-1.0.md).

## Stand

Version 0.7.0, gebaut und getestet unter Windows, der Mac steht noch aus. Die Stufen 1 bis 5 des Konzepts sind gebaut:

- **Fundament.** Dateien und Ordner kommen per Dialog oder durch Ziehen ins Fenster in den „Eingang“, eine Warteschlange, die einen Absturz übersteht. Die Originale liegen unverändert im Archiv.
- **Lesen und Prüfen.** Feste Leser und ein lokales Modell lesen die Werte, der Code prüft sie, Eindeutiges wird von selbst abgelegt, der Rest wartet in „Prüfen“ als Frage mit der markierten Stelle auf der richtigen Seite.
- **Geld.** Konten, Kontoauszüge als PDF und CSV, Buchungen, Verknüpfungen mit Belegen, Umbuchungen, Kategorien je Partner.
- **Von selbst.** Überwachte Ordner, der Download-Ordner, Gmail nur lesend, PayPal und Amazon.
- **Verstehen.** Start mit den nächsten Schritten, Auswertungen, Spartipps, Steuern und der Chat über das Archiv.

Ein Dokument liest sich wie in einem PDF-Leser: die Seiten stehen untereinander und laufen mit dem Mausrad, bei „Ganze Seite“ blättert eine Raste eine Seite um, Strg mit dem Mausrad zoomt an der Stelle des Zeigers, und eine vergrößerte Seite lässt sich mit gedrückter Maustaste verschieben. Was nach dem ersten Blick auf 0.7.0 noch fehlt oder klemmt, steht im Block „After the first look“ der Issues.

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
| `node scripts/check.mjs` | alle Prüfungen: Links, Anforderungen und Issues, Datenschutz, Rust (fmt, clippy, Tests), TypeScript (Typen, Lint, Tests) |
| `node scripts/check.mjs --self-test` | zeigt, dass jede Prüfung bei einem eingebauten Fehler anschlägt |

## Installieren

Unter Windows installiert `Finanzarchiv 2_<Version>_x64-setup.exe` die App für den angemeldeten Benutzer nach `%LOCALAPPDATA%\Finanzarchiv 2`, ohne Administratorrechte. Finanzarchiv 2 liegt neben Finanzarchiv 1.0 und hat einen eigenen Datenordner (`%APPDATA%\de.mrx7904.finanzarchiv2`). Für den Mac baut `node scripts/release.mjs` auf dem Mac ein dmg, ohne Apple-Entwicklerkonto nur ad hoc signiert: Beim ersten Öffnen fragt macOS nach, unter Systemeinstellungen › Datenschutz und Sicherheit lässt es sich „Dennoch öffnen“.

## Datenschutz

Dieses Repository ist öffentlich. Es enthält keine echten Dokumente, Beträge, Namen oder Kontonummern. Alle Testdaten sind erfunden und werden erzeugt. Die Prüfung im Repository schlägt fehl, wenn etwas wie eine IBAN, eine Mailadresse oder ein persönlicher Pfad auftaucht.

## Rechte

Keine Lizenz. Der Quelltext ist öffentlich lesbar, alle Rechte bleiben beim Autor. Eine Weiterverwendung braucht seine Erlaubnis.
