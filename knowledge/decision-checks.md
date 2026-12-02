# Decision: checks decide what is filed by itself

**Decided:** 2026-11-25 with the owner (documents that pass every check are filed by themselves, statements without waiting, at most 10 % of documents wait) · applies to `src-tauri/src/checks.rs`, the stage `checked`, `documents.state`, `decisions`

## Decision

- The stage `checked` runs the checks of a document (`checks::decide`) in one transaction with the stage. A document that passes every check is `filed` and gets a row of `decisions` (migration 0009): the rule, the values it saw with their reader, what it changed and how to undo it. Every other one is `waiting`, with each failed check as its reason. The job ends in `filed` or `waiting` accordingly.
- Each check has a stable id and is stored in `field_checks` with its field and a German sentence, passed or not, so "Warum?" shows the passed ones and the waiting list the failed ones:
  - `check:kind`: the kind is an invoice, receipt, payslip or statement.
  - `check:present`, `check:source`, `check:agree`, per decisive value (the gross of an invoice or receipt, the Brutto and the Netto of a payslip): it was found, it stands in the text or the XML (a value read only from the page image does not), and two independent readers give the same value while none gives another. Readers count by family: the owner, the e-invoice, code, the model, the image. A value the owner confirmed passes alone.
  - `check:sum`: net plus VAT is the gross to the cent and the VAT fits the rate within one cent (an invoice without net and VAT passes, one with only one of them does not, except a net equal to the gross without VAT: a document that shows no tax, as a receipt of a payment, 2026-11-26, #31). Brutto minus the seven deductions is the Netto to the cent.
  - `check:duplicate`: no other document of the kind has the same sender, number (or date) and gross, or the same employer and month. Both of two such documents wait, the owner decides.
  - `check:undone`: the owner undid the automatic filing.
- The value that counts for a field is the one of the strongest reader: the owner, the e-invoice, code, the model, the image.
- A statement was filed by the rule `file.statement:1` without these checks in stage 2, the owner's choice of 2026-11-25. Since #20 it passes `check:balance` instead and is filed by `file.checks-passed:1` like everything else (`decision-statements.md`).
- So that two independent readers exist, the model is asked for the decisive values even when code found them (#14 asked only for the missing ones).
- "Rückgängig" (`checks::undo`) marks the decision undone and lets the document wait. It is never filed by itself again, the check `check:undone` fails until the owner decides in #17.
- Documents of an older archive that were never checked (`state` `open`) get a job at the stage `read` at the next start (`checks::requeue_unchecked`), so the model reads them and the checks decide.


## Without the model (#76)

**Decided:** 2026-11-30, as the issue proposed. While no model answers, a document waits in the stage `model`. When the owner switches on "Ohne Modell lesen" in Einstellungen › Modell (`intake.without_model`, off at the start), the waiting documents and every new one go on to the checks with the values code read, as an app without a model does. A decisive value without its second reader then fails its check and becomes a question in "Prüfen", so nothing is filed on less proof than with the model. A model that is not installed is asked once per start, after "Erneut prüfen" and after a new choice, never every 30 seconds; an Ollama out of reach is still tried again after the rest of 30 s.

## Why

- In 1.0 an automatic acceptance stood on the model's own certainty and on one reading. Here a document is filed only when its decisive values stand in the document, add up, are read the same by two readers of different kinds, and it is no duplicate. Every decision can be explained and undone.

## Measured on 2026-11-26

`npm run measure -- --reader checks --archive <copy>` on a copy of the owner's archive (database and files, counts only), with `gemma4:12b-it-qat`, 69 seconds, the model unloaded afterwards:

- 122 of 132 documents are filed by themselves: the 110 statements, 11 of 18 invoices and the 1 receipt. 10 wait, 7.6 %, within the owner's limit of 10 %.
- Why they wait (a document can fail more than one check): code and model read a different gross 4, the kind is unclear 3 (the 2 documents of kind `other` and the scan, which the image named `other`), another document with the same sender, number and gross 2, the gross read only from the page image 2, net plus VAT is not the gross 2.

## "Prüfen": the review as questions (#17)

- The app has a sidebar (`SidebarRow` of the design system) with "Dokumente" and "Prüfen", which counts what waits. The path in the top bar reads "Prüfen › <group> › <document>", each earlier segment leads back.
- A waiting document belongs to the group of its first failed check, in the order undone, kind, present, source, agree, sum, duplicate (`review::groups`). A group lists its documents oldest first with their question.
- A question names the value, who read it and the sender, for example "Ist 49,99 € der Bruttobetrag von „Beispiel Stadtwerke GmbH“?". The page lies beside it with the line of the first reading marked.
- "Ja" stores the value as a value of the owner (reader `owner`, with the page and line of the reading). "Nein" shows the different readings beside each other and a field for the right value. A typed amount goes through `Cents::parse_de`, a refused one shows its reason. An unclear kind is answered by picking the kind. A failed sum, a possible duplicate and an undone filing are answered with "Ja" (accepted) or "Nein" (it keeps waiting).
- "Nein" (decided by the owner on 2026-11-26, after trying 0.2.0: "Bei Nein wird das Dokument nicht entfernt"):
  - Duplicate: "Nein, Doppel löschen …" asks once, then deletes the document (`documents::delete`). Every row about it goes in one transaction. The original moves to `Papierkorb` beside the archive folder, named by the start of its hash and its original name, until the owner empties it. The documents that waited as its duplicate are checked again and are filed when nothing else holds them.
  - After "Rückgängig": "Nein, zurückhalten" sets the document aside (a value of the owner `hold`). It stays unfiled, leaves "Prüfen", and the list shows it as "zurückgehalten".
  - Value question: "Nein" asks "Welcher Wert stimmt?", with the readings as buttons and a field. The document moves on once one is chosen, "Zurück zur Frage" returns.
- What the owner accepts is a value of the owner under `accept:<check>`. It turns that failed check into a passed one, "Von dir bestätigt: …". A document filed after such an answer gets the rule `file.owner-answered:1`. A value of the owner counts alone and stands above every reading, the readings beside it no longer disagree.
- After every answer the checks run again (`checks::decide`): the document is filed or waits with what is left, and "Prüfen" moves on to the next document of the group.
- Keys: J and K move in a list, Enter opens, 1 and 2 pick a reading once "Nein" opened them, Escape goes back (`src/review/keys.ts`, tested in `keys.test.ts`).

## The net equal to the gross (2026-11-26, #31)

On the owner's mail, 51 of 52 mail texts that failed `check:sum` were receipts that print only the paid amount: no net, no tax, none of the words Netto, Steuer, MwSt or USt. The model gave a net there, in 50 of them equal to the gross. A net equal to the gross without any VAT now adds up ("Keine Steuer ausgewiesen, Netto und Brutto sind gleich."), since it changes no gross and says the tax is nil. `checks::recheck_missing_tax` decides the waiting documents again at start whose sum failed only for want of a tax, a held one is left. Tried on a copy of the owner's archive: 71 of 159 waiting documents filed, 91 of 119 mail texts filed.

## Correcting at the document (#61)

**Decided:** 2026-11-29. A value corrected in Dokumente is a value of the owner, as an answer in "Prüfen" is (`corrections::correct`, parsed by the same `review::typed`). The values the readers read stay; "Rückgängig" removes the owner's value, so the read one counts again, and is offered on every value "von dir". Each correction runs the checks again, and a filed document is named by its template unless the owner named it. When the amount a link is held against changes (the gross of an invoice or a receipt, the netto of a payslip), a link whose booking no longer fits is released, without marking the document as unpaid, so the rules look again. "Art ändern …" sets the kind with the signal `owner`, the readers of that kind read again and the checks run; a statement with bookings keeps its kind, its bookings are the bank's word, and the dialog names "Löschen …". Changing the kind has no "Rückgängig" of its own: choosing the old kind again is its undoing.

## What waited without need (#113, 2026-12-01)

On the owner's "prüfe alle Dokumente, die in Prüfen gelandet sind, und behebe das": a gross the code read from a line that only a gross is named by ("Rechnungsbetrag", "Zahlbetrag", "Gesamtbetrag", "Gesamtsumme", "Bruttobetrag", "Endbetrag", "zu zahlender Betrag"), and that no model read at all, passes `check:agree` with that reason – the owner's word of #85 for payslips ("Rechnung reicht") carried to invoices, since the small model of a computer with 8 GB often reads none. A tax with its rate contained in the gross adds up without a net, and a tax of zero beside a net equal to the gross adds up whatever rate a table beside it prints. A real double still waits for the owner.

## A statement that does not add up is asked, an undone filing stays undone (#144, 2026-12-02)

Found in the bug hunt of the night:
- A statement that failed `check:balance` waited in no group of "Prüfen", was not counted in the sidebar or the tray, and "Zur Frage" found nothing: the owner could not answer it. It now has its group, "Kontostand geht nicht auf", after "Art unklar", with the sums in its question ("Alter Kontostand … und n Buchungen ergeben …, gedruckt ist …. Trotzdem ablegen?") and the answers of an undone filing: "Ja, ablegen" accepts it, "Nein, zurückhalten" sets it aside.
- After a second "Rückgängig" of a filing the owner's earlier "Ja, ablegen" stayed and the next check filed the document by itself again. `checks::undo` now takes that acceptance back.

## Corrections hold the links they should (#137, 2026-12-02)

Found in the bug hunt of the night:
- A correction held the document's links against the whole amount of the booking, so an invoice paid together with others lost its link on any correction; a link now holds against its own part (`links.cents`).
- A payslip is linked on its payout, else its Netto, while a correction held its link against the Netto only: correcting the Netto undid a right link, correcting the payout checked nothing. Both fields now hold the link against the payout, else the Netto, and "Gehalt" takes the payout or the Netto per payslip before it sums them, so two employers in one month, one printing no payout, give no false difference.
- A released link of the owner never came back, as the answered question kept the rules away from the document. A released link now takes the document's question with it and the rules look at once; after "Rückgängig" of the correction they look again too, they do not restore by themselves what the owner released.
- An answer in "Zahlung zuordnen" links only a document that is still free to a booking that still counts, and a corrected sender gives the document its party anew.

## What goes into the sum (#152, 2026-12-02)

`checks::sum_parts` gives `invoice_sum` its net, tax and rate:

- A net or a tax only the model read, on a document whose text names no tax ("steuer" anywhere, or the words MwSt, USt, VAT, Tax), is one it made up and is left out. Seen on PayPal mails that paid part from the bank and part from the balance: the model took the first part for the tax.
- A net of zero beside a gross that is not zero is a "Zwischensumme 0,00 €" and no net.
- Beside a net, a rate counts only from the reader of the tax (or from the owner). The rate of one row of a till's table of rates (the model's "19 %") judged the tax of the whole receipt (the code's total row) and failed it. Without a net the rate of any reader still proves a tax included in the gross (#113).

## The code's gross proved, a net that is the gross (#153, 2026-12-02)

- **A model that took the code's tax for the gross** no longer holds the document when the code's own tax and rate prove the code's gross (`checks::code_proves_gross`): every other gross equals the code's tax, the tax is contained in the code's gross at the rate to the cent, and with the code's net, net and tax make the gross. Seen on seven subscription mails where the model read 0,80 € as the gross of 4,99 €. Any other reading that differs still holds the document, as an image's 17,90 € beside the code's 11,90 € does.
- **A net equal to the gross beside a tax** is the gross read as the net, whoever read it but the owner, and is left out of the sum (#113 did this for the model's own tax only).
- **A gross only code read stands twice** (`checks::gross_stands_twice`) when another line of the text names the gross by a label and prints the same amount: PayPal's sentence "Sie haben eine Zahlung über 2,00 €" and its "Summe 2,00 € EUR".

## A tax without its rate, a net equal to the tax, the code's sum on three lines (#155, 2026-12-02)

- **A tax included without its rate** ("(enthält MwSt. in Höhe von 0,96 €)", no net) adds up when it is contained in the gross at 19 % or at 7 % to the cent (`checks::included_rate`); the detail names the rate found.
- **A net equal to the tax** is the tax read twice, whoever read it but the owner, and is left out of the sum.
- **The code's sum on three lines proves its gross** (`checks::code_sum_adds_up`) when no other reader read the gross: net, tax, rate and gross each read by code from a line, net plus tax is the gross and the tax fits the rate. As a payslip's sum proves the code (#109). A tax alone with its rate proves no gross; any reader that reads the gross otherwise still holds the document. On the owner's archive this filed exactly two documents, an invoice and its receipt whose model read no gross.

## Three questions of linking (#163, 2026-12-02)

After "Zahlung zuordnen" two more groups stand in "Prüfen", both about filed documents, so neither holds a document back: "Beleg und Rechnung" (`link:pair`, "Gehört dieser Beleg zu dieser Rechnung?", answered "Ja" or "Nein") and "Datum fehlt" (`link:date`, "Welches Datum hat das Dokument von …?", answered with a date or "Ohne Datum"). A question of "Zahlung zuordnen" about a booking of another amount starts with "Betrag weicht um … ab.". The rules stand in `decision-payments.md`, "Linking where a person would".

## A fourth group of filed documents (#166, 2026-12-02)

"Von jemand anderem bezahlt?" (`link:paid-by`) stands after "Datum fehlt": an invoice overdue for 30 days that a private person may have paid, with the owner's transfers to that person. "Von … bezahlt …" opens the dialog of Dokumente, "Nein" is a value of the owner (`paid_by_none`). As the other groups about filed documents it holds no document back and is computed when "Prüfen" is opened, with the owner's day as today. The rules stand in `decision-payments.md`, "Paid by someone else".

## Two more questions of "Zahlung zuordnen" (#167, 2026-12-02)

The group `link:choose` asks two things more, both about one filed document and one or a few bookings, answered as every question of the group: the settlement of the credit card an invoice names ("Mit Kreditkarte bezahlt. Gehört das Dokument von … zu dieser Abrechnung?"), whose "Ja" links the invoice's own amount of it, and a booking of the exact amount before the days the rules link in ("Buchung 8 Tage vor dem Datum. Welche Buchung hat das Dokument von … bezahlt?"). Which of the two a stored question is, the core tells from its first booking (`links::asked_as`), nothing is stored for it. "Bezahlt über ein Konto ohne Auszüge" at an invoice is a decision of the owner with "Warum?" and "Rückgängig", a row of `paid_outside` and no row of `decisions`, for the reason `paid_by` is none (#166). The rules stand in `decision-payments.md`, "What the open invoices showed".

## A date that cannot be the document's own (#169, 2026-12-02)

- A new check, `check:date` on the field `invoice_date` (`checks::PLAUSIBLE`), for invoices and receipts: the date that counts lies between 3 years before and 3 days after the day the document arrived (`decision-reading.md`, "Plausible dates"). It passes with "Das Datum … passt zum Eingang am …." and fails with "Das Datum … passt nicht zum Eingang am ….". A date of the owner passes alone. A document without a date gets no row, it is filed and asked in "Datum fehlt".
- Its group "Datum unplausibel" (`check:date invoice_date`) comes last in the order of the reasons, after "Mögliches Doppel". The question is the date question of #163, "Welches Datum hat das Dokument von …?", with the dates offered as buttons (`dates::candidates`), each with its line marked on the page, and a field for another date. There is no "Ohne Datum" here and no "Ja": the answer is a date, stored as a correction of the owner (`corrections::correct`), and it stays.
- "Datum fehlt" (`link:date`) offers the same buttons, the day the mail came first when the text names no date, and keeps "Ohne Datum". It now holds every filed invoice, receipt, contract and delivery note without a date (`dates::undated`).
- `measured::REASONS` names the reason `DATE`.

## A part of a whole, and a card that is only tried (#168, 2026-12-02)

`check:duplicate` still passes for an invoice that is the part of a whole (the invoice of a ride beside the invoice of the ride with its tip), and its sentence names the whole: "Kein Doppel, aber Teil der Rechnung „…“ über …. Das Geld zählt einmal." (`checks::whole_of`, read from the links of the whole, nothing stored for it). The rules write it at once when they find the whole (`checks::name_part`), `judge` gives the same at every later check. The group `link:choose` asks one thing more: an invoice that names no means of payment against the settlements of a credit card around it, "Vielleicht mit Kreditkarte bezahlt. Gehört das Dokument von … zu dieser Abrechnung?", answered as the settlement of #167. The pair question `link:pair` is also asked for a receipt whose order number stands in the text of an invoice of its gross. The rules stand in `decision-payments.md`, "The last open invoices".
