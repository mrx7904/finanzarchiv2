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

Als Letzte kam Einstellungen (#164), in zwei Runden. Der Besitzer am 2026-12-02: „Analysiere das Frontend der Einstellungen und lege ein neues Design dafür an“. Die erste Runde füllte die großen Stufen mit Verläufen, Zählungen und einer Seite „Überblick“. Der Besitzer dazu: „Ich möchte keine Auswertungen in den Einstellungen. Ich möchte einfach ein intuitives Einstellungs UI.“ Und zu den ersten Farben: „Warum sind da auf einmal Farben? Das passt nicht zum Theme der App.“

Die zweite Runde zeigt deshalb schlichte Einstellungen in der Art der Systemeinstellungen. Links eine Liste der zehn Seiten in drei Gruppen ohne Titel (Ordner und Postfächer, dann Modell, Namen, Kategorien und Partner, dann Archiv, Hintergrund, Darstellung und Über), jede mit einem Zeichen, das ihre Seite nennt. Rechts die gewählte Seite als Abschnitte aus Karten, jede Zeile ein kurzes Wort links und ihr Bedienelement rechts (Schalter, Auswahl, Segmente, Knopf, Wert). Der Titel der Seite steht im Pfad der Leiste (Regel 1), nicht noch einmal darunter. Jede Seite ist in jeder Datei gezeichnet und mit einem Klick in der Liste erreichbar, ohne Skript (`:has()` und ein Radiofeld je Seite, `mock.css`, Abschnitt `.e-`).

- **Keine Auswertung.** Kein Diagramm, kein Verlauf, keine Zählung von Buchungen oder Dokumenten, keine Anteile, keine Kacheln. Größere Stufen zeigen dieselben Einstellungen, nur mit mehr Raum.
- **Zustand nur in der Zeile seiner Einstellung.** Was in Ordnung ist („wird beobachtet“, „verbunden“, „bereit“) ist ein graues Wort ohne Farbe. Ein Problem ist die einzige Farbe auf dem Bild: der rote Punkt (`--danger`) an der Seite in der Liste und in der Zeile, dazu oben auf der Seite eine neutrale Zeile mit dem Knopf, der es behebt. Sonst nur Grau von „Graphit“, ein eingeschalteter Schalter ist weiß.
- **Ein „i“ mit Tooltip** (beim Überfahren) steht nur, wo ein Wort nicht reicht. Das Menü „…“ einer Zeile erscheint beim Überfahren: Ordner „Öffnen“, „Ausgelassene zeigen“, „Verlegen …“ (Eingang) oder „Entfernen …“, Postfach „Anmeldung prüfen“ und „Entfernen …“.
- **Leere Zustände und Dialoge.** Ordner und Postfächer ohne Eintrag zeigen `EmptyState`. Die gestrichelte Wahl neben dem Titel (grau) ist Zeichenhilfe und nicht Teil der App: „Mit Einträgen“, „Leer“ und in S „Hinzufügen“, das den Dialog zeigt (ein Pfad und „Wählen …“, bei Gmail Adresse und App-Passwort).
- **Was von der heutigen Seite fehlt.** Die Zahlen von Archiv (Dokumente, Buchungen, Konten), die Zählung der Ordner und der Postfächer und „Warten auf das Modell“ sind Auswertung und stehen nicht mehr da. „Einrichten“ von Modell erscheint nur, wenn das Modell fehlt, und ist nicht gezeichnet.
- **Neue Bausteine bei einer Wahl:** die Kacheln mit kleinem Bild in Darstellung, das „Kategorie hinzufügen“ als Dialog in S und M und als Karte neben dem Editor in L und XL.

| Stufe | Seitenliste | Seite | Kategorien | Partner |
|---|---|---|---|---|
| S | 208 px, Zeichen, Name, roter Punkt | eine Spalte der Breite des Fensters, Abschnitte untereinander | Liste mit Ausgaben und Einnahmen, daneben der Editor (Name, Art, Entfernen) | Liste mit Suche, daneben Name, Kategorie, Zusammenführen und die Schreibweisen |
| M | 272 px | zwei Spalten zu 920 px, jeder Abschnitt in einer eigenen Spalte | Liste von 560 px, Editor von 780 px | dasselbe, Liste 560 px |
| L | 320 px, höhere Zeilen | zwei Spalten zu 1.040 px, weitere Zeilenhöhe | Liste, Editor und die Karte „Neue Kategorie“ nebeneinander, die Zeilen füllen die Höhe | Liste, Editor und die Schreibweisen als eigene Spalte |
| XL | 320 px | drei Spalten zu 1.000 px, damit nichts scrollt | wie L, breiter | wie L, breiter |

Seiten mit weniger Abschnitten als Spalten (Ordner, Modell, Namen, Postfächer) lassen den Rest rechts frei, wie es `decision-views.md` für die Stufen vorsieht.

Zuletzt kam der Weg zur Antwort im Chat (#203). Der Besitzer am 2026-12-08: „dass der Denk- und Toolaufrufsprozess klarer und besser dargestellt wird“. Die vier Dateien `ChatWeg13` bis `ChatWeg5K` zeigen zwei Varianten, jede durch zwölf Zustände einer Frage, jeden mit Denken aus und an. Gewählt wird im gestrichelten Kästchen links unten über der Chatliste, einer Zeichenhilfe und nicht Teil der App: „A“ oder „B“, „Denken aus“ oder „an“, dazu der Zustand als Nummer, sein Wort steht darunter. Was die Varianten vorschlagen und welche empfohlen wird, steht in [`issues/203-chat-process-drafted.md`](../../issues/203-chat-process-drafted.md).

| Stufe | A „Im Gespräch“ | B „Daneben“ |
|---|---|---|
| S | der Weg als Zeilen über der Antwort, eine Zeit je Schritt, der letzte Satz des Denkens, die Antwort wächst mit ungeprüften Beträgen | eine Zeile mit dem, was gerade geschieht, die Antwort erst geprüft |
| M | dazu „Modell geladen“, die Fragen als Chips, Modell und Archiv getrennt, der letzte Schritt mit 5 Zeilen | daneben das Fenster „Weg“ mit Denken, Schritten, 8 Zeilen, Monaten, Entwurf und Prüfung |
| L | jeder Schritt offen mit 10 Zeilen, das ganze Denken, die geprüften Beträge offen | das Fenster in zwei Spalten, die Zeilen füllen ihre Spalte, der Streifen der Zeit |
| XL | dazu Kategorie und Konto je Zeile und der Streifen der Zeit | drei Spalten, Entwurf und Prüfung in eigener Spalte |

Danach kam, wie viel der Chat sagt (#213). Der Besitzer am 2026-12-17: „Quasi eine Art Aufwandsregler. Die Antworten klingen oft sehr monoton.“ `ChatTiefe.html` ist eine einzelne Seite ohne Stufen und zeigt das Feld des Chats mit zwei Varianten des Reglers, jede in der Spalte von S (640 px) und in der vollen Spalte (780 px), dazu eine Frage in drei Tiefen, wie „Passend“ entscheidet und wie ein Satz mit einem unbelegten Betrag wegfällt. Gewählt hat der Besitzer am selben Tag Variante A. Was gilt, steht in [`knowledge/decision-chat.md`](../../knowledge/decision-chat.md), „The depth of an answer (#213)“.

| Datei | A „Antwort“ als Auswahl, gewählt | B vier Segmente, nicht gewählt |
|---|---|---|
| `ChatTiefe.html` | „Antwort“ neben „Bereich“ mit Passend, Knapp, Ausführlich und „Gründlich (langsam)“, Passend vorgewählt; das Wort über den Rechner bricht in S in zwei Zeilen um | dieselben vier als Segmente; das Wort über den Rechner rückt in beiden Breiten in eine eigene Zeile |

## Die Bilder ansehen

Die 36 Dateien `*.dc.html` sind die Entwürfe, mit erfundenen Daten und ohne den Kern. `ansehen.html` zeigt eine davon:

1. `npx vite docs/entwurf-layout --port 1421` starten.
2. `http://localhost:1421/ansehen.html?f=Ausw4K.dc.html` öffnen.
3. Das Fenster auf die Größe der Datei stellen, sie steht in der Tabelle darunter.

| Datei | Größe |
|---|---|
| `Ausw13`, `Ums13`, `Dok13`, `Start13`, `Chat13`, `ChatWeg13`, `Konten13`, `Steuern13`, `Einst13` | 1280 × 832 |
| `Ausw1440`, `Ums1440`, `Dok1440`, `Start1440`, `Chat1440`, `ChatWeg1440`, `Konten1440`, `Steuern1440`, `Einst1440` | 2560 × 1440 |
| `Ausw4K`, `Ums4K`, `Dok4K`, `Start4K`, `Chat4K`, `ChatWeg4K`, `Konten4K`, `Steuern4K`, `Einst4K` | 3840 × 2160 |
| `Ausw5K`, `Ums5K`, `Dok5K`, `Start5K`, `Chat5K`, `ChatWeg5K`, `Konten5K`, `Steuern5K`, `Einst5K` | 5120 × 1440 |

`ChatAgent.html` und `ChatTiefe.html` haben keine Stufen und öffnen sich direkt, etwa `http://localhost:1421/ChatTiefe.html`.

## Was die Bilder sind und was nicht

- Sie zeigen, **was** in welcher Stufe steht, **wie** die Grafiken aussehen und wie dicht eine Ansicht ist. Farben, Abstände und Schrift folgen den Tokens von „Graphit“ in dunkel.
- Sie sind kein Code der App. `mock.css` ist eine Zeichenhilfe, keine Vorlage für `src/ui/`.
- Die Seitenleiste ist nur angedeutet, sie bleibt, wie sie gebaut ist.
- Hell ist nicht gezeichnet. Die Issues verlangen beide Schemata.
- Der Chat nimmt von Claude Desktop die Funktionen, nicht das Aussehen. Farben, Schrift und Bausteine bleiben die von „Graphit“.
- Einige Bausteine brauchen Funktionen, die eigene Issues haben: was zusammengehört (#73), die Suche im Text (#62), bezahlt und offen (#63), das ganze Gehalt (#65).
