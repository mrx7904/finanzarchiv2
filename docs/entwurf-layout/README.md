# Entwurf: das Layout von 13 Zoll bis 5K

**Stand:** 2026-11-28 · mit dem Besitzer an Bildern in echter Größe erarbeitet. Gebaut wird nach den Issues #84, #86 bis #92 und #165 ([`issues/README.md`](../../issues/README.md)). Was am Ende gilt, steht nach #84 in [`knowledge/decision-views.md`](../../knowledge/decision-views.md).

## Der Gedanke

Ein größerer Bildschirm zeigt nicht dasselbe in größer, sondern mehr. Der Besitzer am 2026-11-28: „Ich möchte nicht einfach etwas, was gerade gut aussieht, in größer skaliert haben, sondern mehr Informationen, sinnvoll natürlich, gut skaliert auf die verschiedenen Anzeigegrößen.“

Jede Ansicht hat deshalb vier Stufen. Was eine kleinere Stufe zeigt, zeigt jede größere auch.

| Stufe | Bezugsgröße | Auswertungen | Umsätze | Dokumente |
|---|---|---|---|---|
| S | MacBook Air 13, 1280 × 832 | Kennzahlen, Ausgaben je Monat nach Kategorie, Kategorien, Kontostand je Woche, die größten wiederkehrenden Zahlungen | eine Liste, Monate untereinander, Detail daneben | kompakte Liste, eine Seite, Werte |
| M | 1440p, 2560 × 1440 | dazu Vergleich zum Vorjahr je Kategorie mit Verlauf, Gehalt, alle wiederkehrenden Zahlungen Monat für Monat | drei Monate nebeneinander, darüber die Tage als Leiste | Liste als Tabelle, wer jeden Wert gelesen hat, was zusammengehört, warum abgelegt, Verlauf des Absenders |
| L | 4K, 3840 × 2160 | Ausgaben je Woche, Kategorie mal Monat, vom Kontostand zum Kontostand, größte Empfänger, Kontostand je Tag | vier Monate, jede Zeile mit Kategorie, der Beleg in voller Breite | Eingang je Monat, die ganze Kette von der Mail bis zur wiederkehrenden Zahlung, die letzten Rechnungen, der Text der Seite |
| XL | 5K breit, 5120 × 1440 | fünf Jahre nebeneinander, Kontostand über fünf Jahre | sechs Monate nebeneinander | beide Seiten nebeneinander, alles Weitere als eigene Spalten |

Start und Chat kamen am selben Tag dazu. Sie sind nicht aus den Bausteinen der drei Ansichten oben gesetzt, sondern jede aus ihrer eigenen Aufgabe. Der Besitzer: „Das sollte schon zur jeweiligen Page passen“ und, zum Chat, „Orientiere dich bitte an Claude Desktop Features und Funktionen“.

| Stufe | Start | Chat |
|---|---|---|
| S | der Satz, was wartet, der Kontostand 7 Tage zurück und 16 voraus, daneben „Die Tage um heute“ als Liste | Chatliste und Gespräch, die Aufstellung einer Antwort als Karte |
| M | ein Zeitstrahl 14 Tage zurück und 31 voraus, darunter Zahlungen und Dokumente an ihrem Tag | daneben die Aufstellung als Fenster |
| L | 31 Tage zurück und 45 voraus, dazu Ausgaben je Tag nach Kategorie und zu jedem Eintrag, was geschah | das Fenster mit Übersicht und Buchungen zugleich, dazu die Quellen |
| XL | 45 Tage zurück und 66 voraus, was wartet als Spalte links | zwei Aufstellungen nebeneinander, dazu die Quellen |

Konten und Steuern folgten als Letzte. Der Besitzer dazu: „mir gefallen die Lücken am unteren Bildschirm nicht“ und „bei 13 Zoll musst du bitte nochmal schärfer nachschleifen“. In diesen acht Entwürfen reicht deshalb jede Spalte bis zum unteren Rand, und die Zeilen einer Tabelle teilen sich den Platz.

| Stufe | Konten | Steuern |
|---|---|---|
| S | die Summe, je Konto zwölf Monate als Felder mit dem Saldo darüber, daneben das gewählte Konto Auszug für Auszug | die Abschnitte nach Anlage, daneben der gewählte Abschnitt und wie der gewählte Beleg zählt |
| M | 24 Monate, die Auszüge als volle Tabelle, was den Konten fehlt | alle Abschnitte untereinander, der Beleg mit seiner Seite, das Steuerprofil, wann bezahlt wurde |
| L | fünf Jahre, warum ein Auszug nicht stimmt, mit der Seite, und die Umbuchungen zwischen den eigenen Konten | alle Abschnitte in zwei Spalten, dieselben Belege nach dem Tag der Zahlung, das Jahr neben dem nächsten |
| XL | dasselbe als vier Spalten | dasselbe als fünf Spalten |

Als Letzte kam Einstellungen (#164). Der Besitzer am 2026-12-02: „Analysiere das Frontend der Einstellungen und lege ein neues Design dafür an“. Anders als die anderen Ansichten hat sie viele Seiten. Jede Datei zeigt deshalb die Seiten Überblick, Ordner, Postfächer (leer, leer mit Dialog nur in S, mit zwei Postfächern), Modell, Kategorien und Partner. Ein Klick auf einen Eintrag der Seitenliste wechselt die Seite, ohne Skript (`:has()` und ein Radiofeld je Seite, `mock.css`, Abschnitt `.e-`). Die gestrichelte Wahl neben dem Titel von Postfächer ist Zeichenhilfe und nicht Teil der App. Die Seitenliste ist in Gruppen ohne Titel geteilt (Überblick, dann Ordner und Postfächer, dann Modell, Namen, Kategorien und Partner, dann Archiv, Hintergrund und Darstellung, Über am Fuß) und trägt Zeichen, die ihre Seite nennen.

| Stufe | Seitenliste | Überblick | Ordner und Postfächer | Modell | Kategorien | Partner |
|---|---|---|---|---|---|---|
| S | Zeichen, Name, roter Punkt bei einem Problem | vier Zustandszeilen, Kennzahlen, Sicherungen | der gewählte Ordner mit seinen ausgelassenen Dateien unter der Liste, leeres Postfach als `EmptyState` mit Dialog | Werte, zwei Schalter, die Modelle als Liste | Liste mit Buchungen und Anteil, daneben das Detail | Liste mit Detail, Schreibweisen, Kategorie |
| M | dazu der Wert je Seite | vier Kacheln mit Verlauf, Sicherungen, Eingang der 30 Tage, Archiv | Detail mit Verlauf der Monate, übernommen und ausgelassen, Form neben dem leeren Postfach, Runden je Postfach | dazu was wartet und was zuletzt gelesen wurde, gelesen je Tag | Tabelle mit Art, Summe und Monaten, Detail mit Monaten, Partnern, Buchungen | Tabelle mit Kategorie, Dokumenten, Summe, Detail mit Dokumenten und Buchungen |
| L | dazu eine Zeile Zustand unter dem Namen | 90 Tage, zwei Verläufe, Dokumente nach Art, Ordner und Postfächer | 36 Monate, Gründe, beide Listen nebeneinander, Belege nach Absender | zwei Verläufe über 90 Tage | dazu der größte Partner, wer die Kategorie wählte, Monate je Zeile | dazu wer die Kategorie wählte, Monate je Zeile, 36 Monate |
| XL | wie L | 180 Tage, vier Spalten | drei Spalten, Gründe und Verlauf nach Ordner, Zuletzt übernommen als eigene Spalte | Zuletzt gelesen als eigene Spalte, 180 Tage | Detail als zwei Spalten | Detail als zwei Spalten |

## Die Bilder ansehen

Die 32 Dateien `*.dc.html` sind die Entwürfe, mit erfundenen Daten und ohne den Kern. `ansehen.html` zeigt eine davon:

1. `npx vite docs/entwurf-layout --port 1421` starten.
2. `http://localhost:1421/ansehen.html?f=Ausw4K.dc.html` öffnen.
3. Das Fenster auf die Größe der Datei stellen, sie steht in der Tabelle darunter.

| Datei | Größe |
|---|---|
| `Ausw13`, `Ums13`, `Dok13`, `Start13`, `Chat13`, `Konten13`, `Steuern13`, `Einst13` | 1280 × 832 |
| `Ausw1440`, `Ums1440`, `Dok1440`, `Start1440`, `Chat1440`, `Konten1440`, `Steuern1440`, `Einst1440` | 2560 × 1440 |
| `Ausw4K`, `Ums4K`, `Dok4K`, `Start4K`, `Chat4K`, `Konten4K`, `Steuern4K`, `Einst4K` | 3840 × 2160 |
| `Ausw5K`, `Ums5K`, `Dok5K`, `Start5K`, `Chat5K`, `Konten5K`, `Steuern5K`, `Einst5K` | 5120 × 1440 |

## Was die Bilder sind und was nicht

- Sie zeigen, **was** in welcher Stufe steht, **wie** die Grafiken aussehen und wie dicht eine Ansicht ist. Farben, Abstände und Schrift folgen den Tokens von „Graphit“ in dunkel.
- Sie sind kein Code der App. `mock.css` ist eine Zeichenhilfe, keine Vorlage für `src/ui/`.
- Die Seitenleiste ist nur angedeutet, sie bleibt, wie sie gebaut ist.
- Hell ist nicht gezeichnet. Die Issues verlangen beide Schemata.
- Der Chat nimmt von Claude Desktop die Funktionen, nicht das Aussehen. Farben, Schrift und Bausteine bleiben die von „Graphit“.
- Einige Bausteine brauchen Funktionen, die eigene Issues haben: was zusammengehört (#73), die Suche im Text (#62), bezahlt und offen (#63), das ganze Gehalt (#65).
