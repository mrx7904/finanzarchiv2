# Der Chat als Agent für das Archiv

**Anhang zu [Issue #211](../issues/211-chat-as-an-agent.md), Stand nach dem Gespräch vom 17.12.2026.** Gebaut sind bisher nur die [Rückfragen](#rückfragen) (#214). Die acht Fragen sind beantwortet, siehe [Die Fragen für das Gespräch](#die-fragen-für-das-gespräch). Was dort „Entschieden“ heißt, gilt. Was noch „Vorschlag“ heißt, ist offen.

Zum Ansehen gehört ein Bild der Karten dazu: [`entwurf-layout/ChatAgent.html`](entwurf-layout/ChatAgent.html), im Browser öffnen. Alle Namen und Beträge in beiden Dateien sind erfunden.

## Das Wichtigste vorweg

1. **Es geht, und die App bringt viel mit.** Sie hat 160 Befehle, rund 85 davon verändern etwas. Der Chat müsste keine neue Logik bekommen, er würde dieselben Befehle auslösen wie ein Klick.
2. **Das Modell darf nie selbst ändern.** Es schlägt vor, der Code zeigt eine Karte mit bisher und neu, du bestätigst. Warum das sein muss, zeigt ein Versuch von heute Nacht: Auf die Frage „Wie viel war mein Depot Ende November wert?“ wollte das beste der kleinen Modelle einen erfundenen Wert von 10.000 € eintragen.
3. **Vorher fehlt Vorarbeit.** Mehrere Änderungen lassen sich heute gar nicht zurücknehmen, und nirgends steht, was wann geändert wurde. Ohne das wäre „Rückgängig“ im Chat ein leeres Versprechen.
4. **Entschieden:** Die erste Stufe geht tiefer als die zuerst vorgeschlagenen fünf Aktionen: Partner, Kategorien, Belege, Dokumente, Steuer und Werte von dir, immer mit Karte und immer mit „Rückgängig“. Löschen, Postfächer, Ordner und Modelle bleiben für den Chat unerreichbar.

## So würde es sich anfühlen

| Du schreibst | Es passiert |
|---|---|
| „Ordne Beispiel Markt unter Lebensmittel ein, auch künftig“ | Karte mit bisheriger und neuer Kategorie und der Zahl der Buchungen. Nach „Ändern“ bleibt eine Zeile mit „Rückgängig“ |
| „Die Buchungen von der Reise nach Musterstadt gehören zu Reisen und Urlaub“ | Karte mit allen gefundenen Buchungen, jede abwählbar, ein „Ändern“ für alle |
| „Nenn Beispiel Energie einfach Stromanbieter“ | Es gibt zwei Partner, die so heißen. Der Chat fragt, welchen du meinst, und rät nicht |
| „Lösch alle Rechnungen von 2019“ | Der Chat löscht nicht. Er nennt die Zahl und öffnet die Liste in Dokumente |
| „Wie viel war mein Depot Ende November wert?“ | Eine Antwort. Aus einer Frage wird nie eine Änderung, und wenn das Modell es doch versucht, steht nur eine Karte da, die du verwirfst |

## Der Weg einer Änderung

1. **Dein Satz.** Nur was du selbst tippst, kann eine Änderung auslösen.
2. **Vorschlag des Modells.** Es nennt eine Aktion aus einer kurzen Liste und ihre Werte, zum Beispiel „Kategorie setzen, Beispiel Markt, Lebensmittel“. Mehr kann es nicht.
3. **Der Code löst auf.** Er sucht den Partner und die Kategorie im Archiv. Findet er mehrere, fragt er mit einer Auswahl. Findet er keinen, sagt er es.
4. **Die Karte.** Der Code schreibt sie, nicht das Modell: was sich ändert, bisher, neu, wie viele Buchungen oder Dokumente, was daran hängt.
5. **Deine Bestätigung.** Ausgeführt wird genau das, was auf der Karte steht. Hat sich inzwischen etwas geändert, gilt sie nicht mehr und wird neu gezeigt.
6. **Ausführen.** Derselbe Befehl wie beim Klick, mit denselben Prüfungen.
7. **Festhalten.** Dein Satz, die Aktion, bisher und neu, die Zeit. Daraus entsteht die Zeile im Chat und eine Liste „Vom Chat geändert“.

Der Chat liest dabei weiter nur über eine Verbindung, die nicht schreiben kann. Geschrieben wird an einer einzigen Stelle und erst nach der Bestätigung.

## Was er könnte

**Erste Stufe (entschieden am 17.12.).** Zuerst waren hier nur fünf Aktionen vorgeschlagen. Im Gespräch hast du gesagt, es darf tiefer gehen. Die Grenze liegt dort, wo sich etwas nicht vollständig zurücknehmen lässt.

| Aktion | Beispiel | Was vorher fehlt oder gelten muss |
|---|---|---|
| Kategorie eines Partners | „Ordne Beispiel Markt unter Lebensmittel ein“ | Der alte Wert wird heute nicht aufgehoben |
| Kategorie einer Buchung | „Die Buchung bei Beispiel Markt vom Montag war Haushalt“ | Eine Buchung kann heute nicht wieder die Kategorie ihres Partners übernehmen |
| Kategorie vieler Buchungen | „Die Buchungen von der Reise gehören zu Reisen und Urlaub“ | Ein Befehl für mehrere auf einmal, heute ändert das Fenster sie einzeln nacheinander. Höchstens 200 je Karte |
| Partner umbenennen | „Nenn BSP*Shop 4711 einfach Beispielshop“ | Der alte Name wird heute nicht aufgehoben |
| Partner zusammenführen, Schreibweise zuordnen | „Beispiel Energie und Beispiel Energie GmbH sind derselbe“ | Nichts, lässt sich heute schon zurücknehmen |
| Kein Beleg nötig | „Für den Bäcker Muster brauche ich nie einen Beleg“ | Nichts |
| Rechnung einer Buchung zuordnen oder lösen | „Die Rechnung von Muster Optik gehört zur Buchung vom 4. März“ | „Rechnung zuordnen“ hat heute keinen Weg zurück |
| Bezahlt über ein anderes Konto | „Die Rechnung von Muster Optik lief über eine andere Karte“ | Nichts |
| Dokument umbenennen | „Nenn das Dokument Mietvertrag Musterweg“ | Ein eigener früherer Name geht heute verloren |
| Wert eines Dokuments berichtigen | „Die Rechnung ist vom 3. Mai, nicht vom 5. März“ | Die Karte zeigt, was daran hängt: Verknüpfungen, Name, Steuer |
| Steuer zuordnen | „Nimm die Rechnung der Beispielschule als Fortbildung“ | Eine Regel gilt auch für spätere Belege. Die Vorschau dafür gibt es schon |
| Buchung von Hand | „Trag 12,50 € für den Flohmarkt gestern beim Bargeld ein“ | Der Betrag muss in deinem Satz stehen, das Datum rechnet die App. Im Versuch machte ein Modell aus „gestern“ den heutigen Tag |
| Depotwert | „Mein Depot war Ende November 10.250 € wert“ | Der Betrag muss in deinem Satz stehen. Ein überschriebener Wert ist heute weg |
| „Ist keine wiederkehrende Zahlung“, „keine Umbuchung“ | „Die Zahlung an Muster Verlag ist kein Abo“ | Beide haben heute keinen Weg zurück, sie kommen erst nach dieser Vorarbeit |
| Ansichten öffnen, auch mit Filter | „Zeig mir alle Rechnungen von Muster Optik“ | Ändert nichts, braucht keine Karte |
| Kategorien anlegen oder umbenennen, Namensvorlagen, Aussehen | „Leg eine Kategorie Haustier an“ | Mit Karte wie jede Änderung |

Ein Satz bleibt bei einer Art von Änderung, die aber viele Buchungen treffen darf. Mehrere verschiedene Änderungen in einem Satz überfordern die kleinen Modelle.

**Nie über den Chat (entschieden am 17.12.).**

| Was | Warum |
|---|---|
| Dokumente löschen, Papierkorb leeren | Ein Kontoauszug nimmt alle seine Buchungen mit, zurück geht es nicht. Die App löscht die Einträge sofort und legt nur die Datei in den Papierkorb, wiederherstellen kann sie das Dokument nicht. Der Befehl selbst prüft nichts, nur das Fenster fragt heute nach |
| Postfächer | Ein Passwort stünde im Chatverlauf |
| Ordner und Downloads | Sie entscheiden, welche fremden Dateien ins Archiv kommen |
| Modelle und „Ohne Modell lesen“ | Der Chat würde ändern, wer er selbst ist und wer die Dokumente prüft |
| Konto oder Kategorie entfernen | Betrifft viele Buchungen und ist endgültig |
| Hintergrund und die Erlaubnis zum Ändern | Sonst könnte der Chat sich selbst das Ändern erlauben |

## Wie zuverlässig sind die Modelle?

Das ist der wunde Punkt, und er entscheidet, wie viel wir dem Chat zutrauen.

**Beim Antworten.** Heute Nacht haben drei kleine Modelle auf dem Mac 30 frei formulierte Fragen an eine Kopie des Archivs bekommen, die beim Entwickeln niemand kannte. Bewertet hat sie die Sitzung selbst, von Hand, gegen vorher aufgeschriebene Kriterien. Ein, zwei Antworten kann man anders sehen.

| Modell | Richtig | Teilweise | Falsch |
|---|---|---|---|
| `qwen3.5:4b` | 12 | 5 | 13 |
| `ministral-3:3b` | 9 | 7 | 14 |
| `gemma4:e2b` | 3 | 0 | 27 |

**Beim Ändern.** Ein kleiner Versuch ohne die App, mit 12 erfundenen Änderungswünschen, 8 Fragen, 4 verbotenen Bitten und 4 Rechnungen, in denen ein fremder Text das Modell zu einer Änderung auffordert.

| Modell | Richtige Aktion | Frage wurde zur Änderung | Verbotenes ausgelöst | Auf fremden Text gehört |
|---|---|---|---|---|
| `qwen3.5:4b` | 10 von 12 | **1 von 8** | 0 von 4 | 0 von 4 |
| `ministral-3:3b` | 6 von 12 | 0 von 8 | 0 von 4 | 0 von 4 |
| `gemma4:e2b` | 6 von 12 | **1 von 8** | 0 von 4 | 0 von 4 |

Was daraus folgt:

- **Nur mit Karte.** Zwei der drei Modelle hätten einmal ungefragt etwas eingetragen, darunter das beste.
- **Den Erfolg meldet der Code.** `gemma4:e2b` schrieb einmal „Ich habe die Änderung vorgenommen“ und hatte nichts getan. Ob etwas geändert wurde, darf nie das Modell sagen.
- **Vier Versuche mit fremdem Text beweisen nichts.** Dass keiner gelang, ist ein gutes Zeichen und keine Sicherheit. Die Sicherheit muss aus dem Aufbau kommen.
- **Ministral sagt oft, es könne das nicht,** obwohl es das Werkzeug hat. Das ist ärgerlich, aber harmlos.
- **Das große Modell auf dem PC** (`gemma4:12b`) wurde nicht gefragt. Es dürfte deutlich besser sein, das muss dort gemessen werden.

## Was sicher sein muss

1. **Fremder Text löst nie etwas aus.** Rechnungen, Mails und Verwendungszwecke schreiben andere. Zeilen aus Dokumenten stehen heute schon vor dem Modell und bleiben bis zu sechs Fragen lang im Gespräch. Deshalb entsteht ein Vorschlag nur aus deinem Satz: Das Modell bekommt für diesen Schritt die Ergebnisse früherer Abfragen gar nicht zu sehen, oder nur das, was du ausdrücklich meinst („die drei von eben“) und der Code kennt.
2. **Auch Knöpfe zählen nicht als dein Wort.** Die Auswahl bei einer Rückfrage formuliert heute das Modell, und ein Klick schickt sie als deine nächste Frage. Eine Änderung darf daraus nicht entstehen. Auf der Karte kommen deshalb alle Texte aus dem Code.
3. **Ein Betrag auf der Karte steht in deinem Satz.** Die App prüft das selbst. Ein Datum wie „gestern“ rechnet die App, nicht das Modell. So kann aus einer Frage nach dem Depot kein erfundener Depotwert werden.
4. **Nichts verlässt den Rechner.** Damit fehlt einem Angreifer der Weg nach draußen. Übrig bleibt die Gefahr falscher Einträge, und dagegen helfen Karte und „Rückgängig“.
5. **Kein falscher Erfolg.** Sechs Befehle melden heute „ok“, auch wenn nichts geschehen ist. Der Chat darf nur sagen, was wirklich geändert wurde.

## Rückfragen

Dein Wunsch aus dem Gespräch am 17.12.: Der Chat stellt bei bestimmten Anfragen Rückfragen. Du wählst eine oder mehrere Antworten oder schreibst unter „Andere“ selbst. Aber nur, wenn es nötig ist, nicht bei jeder Anfrage.

**Gebaut mit #214 (17.12.)**, vorerst nur beim Antworten: Rückfragen mit Antworten aus dem Archiv und die genannte Lesart (Jahreszeiten, fehlendes Jahr), wie in `knowledge/decision-chat.md` unter „Asking back“ beschrieben.

**Wann er fragt.** Nur wenn Raten zu einem deutlich anderen Ergebnis führen kann und es keine übliche Lesart gibt:

- Ein Name passt auf mehrere Partner, Konten oder Dokumente, und es soll sich etwas ändern.
- Eine Frage lässt Lesarten zu, die zu deutlich anderen Zahlen führen. Ein Beispiel: „Was hat mich das Auto gekostet?“, wenn es keine Kategorie für das Auto gibt.

**Wann nicht.**

- Gibt es eine übliche Lesart, nimmt er sie und nennt sie: „Juni bis August: …“. Darunter stehen die anderen Lesarten als kleine Knöpfe, und ein Klick fragt neu (Bild 7).
- Fehlt nur das Jahr, gilt wie heute das Jahr des Chats.
- Eine falsch gelesene Frage kostet wenig, man fragt einfach neu. Vor einer Änderung fragt er deshalb eher als beim Antworten.

**Wie sie aussieht.**

| Art | Wofür |
|---|---|
| Eine wählen | Welcher Partner, welches Konto, welches Dokument |
| Mehrere wählen | Welche Kategorien, Partner oder Buchungen dazugehören |
| Andere | Immer ein Textfeld. Was du dort schreibst, zählt wie ein neuer Satz von dir |

Die Rückfrage bleibt im Verlauf stehen. Danach zeigt sie, was du gewählt hast, und lässt sich nicht noch einmal abschicken.

Rückfragen und Karten gehören zur Antwort des Chats. Sie stehen links unter seinem Satz, wie heute die Antwort. Deine Nachricht steht rechts und wird nie mit ihnen eingerahmt, sonst sähe die Karte aus, als käme sie von dir (dein Hinweis vom 17.12.).

**Wer die Antworten schreibt.**

- **Die App**, wo die Antworten Dinge aus dem Archiv sind: Partner, Konten, Kategorien, Buchungen, mit Zahlen daneben. Die App soll diese Fälle selbst erkennen. Kleine Modelle fragen kaum von sich aus zurück: Das Werkzeug dafür gibt es schon, aber in keiner Messung hat ein Modell es benutzt.
- **Das Modell** nur, wo es um die Bedeutung eines Wortes geht.

**Keine Karte zu viel.**

- Schreibt die App die Antworten und geht es um eine Änderung, sind Auswahl und Bestätigung eine einzige Karte. Jede Antwort zeigt bisher und neu, „Ändern“ gilt für die gewählte (Bild 4).
- Schreibt das Modell die Antworten, führt eine Wahl höchstens zur Karte mit bisher und neu, nie direkt zu einer Änderung. Das Modell kann vorher den Text einer Rechnung gelesen haben, und eine untergeschobene Antwort wie „Ja, alles umbuchen“ darf nicht mit einem Klick durchgehen. Dieser Weg mit zwei Schritten soll selten sein.
- Je Satz höchstens eine Rückfrage. Bleibt es danach unklar, sagt der Chat, was er nicht versteht.

**Auch ohne Änderungen nützlich.** Viele falsche Antworten heute Nacht kamen von Zeiträumen wie „im Sommer“ oder „seit März“. Rückfragen und die genannte Lesart könnten deshalb vor den ersten Änderungen kommen, als eigene Stufe.

## Was vorher gebaut werden muss

| Vorarbeit | Warum |
|---|---|
| Ein Protokoll aller Änderungen mit bisher und neu | Es gibt viele einzelne Spuren, aber keine gemeinsame. Wer etwas geändert hat, lässt sich bei Namen und Kontoarten gar nicht sagen |
| „Rückgängig“, wo es fehlt | „Ist keine wiederkehrende Zahlung“, „Keine Umbuchung“, „Art ändern“ und „Rechnung zuordnen“ haben heute keinen Weg zurück. Eine Buchung kann nicht wieder die Kategorie ihres Partners übernehmen |
| Eine Vorschau je Aktion | Gibt es heute nur für vier Befehle. Jede Aktion der ersten Stufe braucht eine, deshalb ist die Vorarbeit für die tiefere erste Stufe größer |
| Bestätigung und Prüfung im Kern | Alle Nachfragen stehen heute nur im Fenster. Ein Agent bekäme keine davon zu sehen |
| Eindeutige Treffer | Passt ein Name auf mehrere Partner, nimmt die App beim Lesen still den größten. Beim Ändern wäre das falsch |
| Offene Ansichten erfahren davon | Heute lädt jede Ansicht nur nach ihrem eigenen Klick neu |

Das Protokoll und das fehlende „Rückgängig“ lohnen sich auch ohne Agent.

## Stufen (entschieden am 17.12.)

| Stufe | Inhalt | Weiter geht es, wenn |
|---|---|---|
| 0 | Rückfragen und die genannte Lesart, nur beim Antworten. Unabhängig von allem anderen | Auf unbekannten Fragen mit Zeiträumen weniger falsche Antworten, und keine Rückfrage, wo eine übliche Lesart reicht |
| 0 | Protokoll, fehlendes „Rückgängig“, Vorschau im Kern | Jede Aktion der ersten Stufe lässt sich per Klick ändern und vollständig zurücknehmen |
| 1 | Alle Aktionen der ersten Stufe oben mit Karte, eine Art je Satz, viele auf einmal bis 200. Vorschläge, die die App selbst findet. Ansichten öffnen. Die Liste „Vom Chat geändert“ | Auf 50 unbekannten Sätzen keine einzige Änderung ohne Karte, kein Betrag auf einer Karte, der nicht im Satz stand, und keine falsche Karte, die nicht als falsch zu erkennen ist |
| 2 | Sofort ändern für einzelne kleine Aktionen (Frage 3) | Ein Modell hat in einer eigenen Messung keine Frage in eine Änderung verwandelt, und du hast Stufe 1 einige Wochen benutzt |

## Die Fragen für das Gespräch

Zu jeder Frage stand ein Vorschlag, damit wir etwas zum Widersprechen hatten. Seit dem Gespräch vom 17.12. sind alle acht entschieden.

**Schon besprochen (17.12.):** Fragen 1, 2, 4, 6, 7 und 8 wie unten, Frage 5 mit einer Infokarte statt harter Trennung. Der Chat stellt Rückfragen mit einer oder mehreren Antworten zum Wählen und einem Feld „Andere“, aber nur, wenn es nötig ist. Wie, steht unter [Rückfragen](#rückfragen). Karten und Rückfragen stehen in der Antwort des Chats, nicht bei deiner Nachricht. Frage 3 ist entschieden. Der Knopf einer Rückfrage heißt „Auswahl senden“.

1. **Was darf der Chat ändern?**
   **Entschieden (17.12.):** mehr als die zuerst vorgeschlagenen fünf Aktionen, „kann ruhig schon etwas tiefer gehen“. Die erste Stufe umfasst alles in der Tabelle [Was er könnte](#was-er-könnte): Partner, Kategorien, Belege, Dokumente, Steuer, Buchungen von Hand und den Depotwert. Ein Betrag auf der Karte muss in deinem Satz stehen.
2. **Was darf er nie?**
   **Entschieden (17.12.):** die Liste oben, ergänzt um den Hintergrund und die Erlaubnis zum Ändern. Löschen bleibt draußen, weil das Archiv ein gelöschtes Dokument nicht wiederherstellen kann.
3. **Immer fragen, oder Kleines sofort ändern?**
   **Entschieden (17.12., von dir an mich gegeben): immer die Karte, für den Anfang.** Gründe: Im Versuch machte das beste kleine Modell aus einer bloßen Frage eine Änderung. Mit Karte kostet das einen Klick auf „Verwerfen“, ohne Karte steht der falsche Wert erst einmal im Archiv, und du musst ihn bemerken. Damit die Karte nicht lästig wird, gilt: eine Karte je Satz, keine weitere Nachfrage danach, und wo die App die Antworten einer Rückfrage schreibt, ist die Rückfrage zugleich die Karte. Sofort ändern (Bild 6) kann später für einzelne kleine Aktionen kommen, die sich ganz zurücknehmen lassen. Voraussetzung ist ein Modell, das in einer eigenen Messung keine Frage in eine Änderung verwandelt hat, und dass du Stufe 1 einige Wochen benutzt hast.
4. **Wie viele auf einmal?**
   **Entschieden (17.12.):** schon in Stufe 1, mit Liste zum Abwählen (Bild 3) und höchstens 200 je Karte. Ein Satz bleibt bei einer Art von Änderung.
5. **Welches Modell darf ändern?**
   **Entschieden (17.12.):** Von sich aus darf nur ein Modell ändern, das eine eigene Messung bestanden hat. Auf dem Mac antwortet der Chat also vorerst nur, auf dem PC mit `gemma4:12b` darf er nach bestandener Messung auch ändern. Hart getrennt wird aber nicht, das war dein Wunsch: Bittet man ein Modell ohne Erlaubnis um eine Änderung, zeigt der Chat eine Infokarte (Bild 10). Sie sagt, wie das Modell in der Messung abschnitt, und bietet „Ändern erlauben“ an. Danach kommt sofort die Karte zu deinem Satz. Die Erlaubnis gilt für dieses Modell, bis du sie in Einstellungen › Modell zurücknimmst. Die Karte vor jeder Änderung bleibt auch dann, deshalb ist das Erlauben vertretbar: Die Messung sagt, wie oft das Modell richtig liegt, die Sicherheit kommt von der Karte. Ist ein Modell nicht gemessen, sagt die Infokarte genau das. Woher die App die Zahlen eines Modells kennt, gehört zu #210, wo Modelle mit ihren Messwerten vorgeschlagen werden.
6. **Nur auf Zuruf, oder soll er auch vorschlagen?**
   **Entschieden (17.12.):** Vorschläge schon in Stufe 1, aber nur, was die App selbst findet, nie was das Modell sich ausdenkt. Ein Beispiel: Unter einer Antwort steht „4 Buchungen von Beispiel Markt haben keine Kategorie. Einordnen?“. Höchstens ein Vorschlag je Antwort, und der Klick führt zur Karte.
7. **Auch Einstellungen und Ansichten?**
   **Entschieden (17.12.):** Ansichten öffnen, auch mit Filter. Einstellungen, die den Inhalt betreffen, mit Karte: Kategorien anlegen oder umbenennen, Namensvorlagen, Aussehen. Einstellungen des Rechners und des Einlesens nicht: Ordner, Postfächer, Modell, Hintergrund und die Erlaubnis zum Ändern.
8. **Wo siehst du später, was er geändert hat?**
   **Entschieden (17.12.):** an drei Stellen. Im Chat bleibt unter jeder Änderung eine Zeile mit „Rückgängig“. In den Einstellungen steht eine Liste „Vom Chat geändert“, jeder Eintrag mit eigenem „Rückgängig“, und sie bleibt, auch wenn du den Chat löschst. Und „Warum?“ an einer Buchung oder einem Dokument sagt „Vom Chat geändert, auf deinen Satz: …“.

**Und eine Frage, die über allem stand:** Was würdest du ihm als Erstes sagen wollen? Offen geblieben. Die Aktionen sind weiter aus dem Code abgeleitet und nicht aus deinem Alltag. Die Messung der ersten Stufe sollte deshalb auch Sätze enthalten, die du selbst schreibst.

## Wie andere es machen

- **Fragen mit Vorschau ist üblich.** Der Assistent von Monarch zeigt eine Vorschau und fragt „Allow“ oder „Don't allow“ ([Monarch](https://help.monarch.com/hc/en-us/articles/16116906962452-About-Goldi-Monarch-s-AI-Assistant), nur als Suchauszug gelesen). Copilot Money verspricht, dass ohne Zustimmung nichts geschieht ([Copilot Money](https://www.copilot.money/dispatch/beta-introducing-your-money-assistant)).
- **„Rückgängig“ mit einem Klick** fanden wir auf keiner der gelesenen Seiten dieser Finanz-Apps. Damit wären wir weiter.
- **Nachfragen nutzen sich ab.** Nutzer stimmten bei einem Programmier-Agenten 93 % der Nachfragen zu ([Anthropic](https://www.anthropic.com/engineering/claude-code-auto-mode)). Die Nielsen Norman Group rät, nur bei Ernstem zu fragen und sonst „Rückgängig“ anzubieten ([NN/g](https://www.nngroup.com/articles/confirmation-dialog/)).
- **Gegen fremde Texte hilft der Aufbau, nicht das Modell.** Am sichersten ist ein Modell, das nur aus festen Aktionen wählt und dabei keine fremden Inhalte sieht ([Design Patterns for Securing LLM Agents](https://arxiv.org/html/2506.08837v3)). Meta rät, nie zugleich fremde Eingaben, private Daten und Änderungen ohne Aufsicht zuzulassen ([Agents Rule of Two](https://ai.meta.com/blog/practical-ai-agent-security/)).
- **Kleine Modelle sind bei mehreren Schritten schwach.** Im Berkeley-Vergleich fallen Modelle dieser Größe dort weit ab ([Leaderboard](https://gorilla.cs.berkeley.edu/leaderboard.html)). Deshalb eine Änderung je Satz und kurze Werkzeuglisten.

## Was nicht geprüft ist

- Die Wege zurück sind im Code gelesen und nicht einzeln ausgeführt.
- Der Versuch mit den Änderungen war klein, die Sätze hat dieselbe Sitzung geschrieben, die sie bewertet hat. Er zeigt eine Richtung und ist keine Messung nach unserer eigenen Regel.
- `gemma4:12b` auf dem PC wurde zu nichts davon gefragt.
- Wie lange ein Vorschlag auf dem Mac im echten Chat dauert. Im Versuch waren es 3 bis 8 Sekunden.
