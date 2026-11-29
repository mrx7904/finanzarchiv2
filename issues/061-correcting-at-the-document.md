# #61 Correcting a value and the kind at the document

**Goal:** The owner corrects a wrong value or a wrong kind where it is seen, in Dokumente, and reaches the question of a waiting document from there.
**Requirements**: FA-61 · **Depends on**: #46, #47

As of 0.7.0 a value is corrected only by answering a question in "Prüfen". A document filed with a wrong value, or with the wrong kind, cannot be put right in Dokumente: its values are read-only (`Documents.tsx`), and the core has no command for it beside `answer_question`. A waiting document shows why it waits but no way to its question. "Neu lesen lassen" stays rejected (`knowledge/decision-views.md`, "Known limits").

## Done when

- [x] Each value of a document in Dokumente has "Ändern": the owner types the right value, it is parsed by the core as in "Prüfen" (an amount as printed in German, a date, a text), refused with its reason at the field when it does not parse.
- [x] The typed value is stored as a value of the owner (FA-15), the document goes through the checks again, and its name follows the template unless the owner named it.
- [x] A value the document has none of can be added from the fields of its kind.
- [x] "Art ändern …" in the menu of a document sets the kind. The values are read again for that kind, and the document is checked again. A statement with bookings is not changed this way: the dialog says so and names "Löschen …".
- [x] A correction is a decision with "Rückgängig", which brings the read value back.
- [x] A waiting document shows "Zur Frage" beside its reasons, which opens its first question in "Prüfen" with the arrow back to the document.
- [ ] A document already linked to a booking whose amount is corrected is held against that booking again: the link stays when it still fits, else it becomes a question.
- [x] Tests in the core cover each of the points above with invented documents.

## Evidence

- The core: `corrections.rs` with `corrections::tests` (5): a corrected gross files a waiting invoice, is the chosen value and names the document, "Rückgängig" brings the read value and the question back; a value that does not parse and a field the kind lacks are refused with their reason and store nothing; a missing value is added from the fields of the kind; the kind changes with the signal `owner` while a statement with bookings keeps its kind and the reason names "Löschen"; a link stays for the same amount and is released for another. Released, the rules of #24 link it again to a booking that fits or ask when several fit; when none fits, no question is asked, so that item stays open. Commands `correct_value`, `undo_correction`, `change_kind`, `document_fields`, `document_question`.
- Seen on 2026-11-29 in the browser with the stand-in: "Ändern" on every value, "zwölf" refused at the field, "129,00 €" taken as "von dir" with "Rückgängig", which brought "119,00 €" back; "Wert hinzufügen" lists the missing fields; "Art ändern …" on a statement says it keeps its kind; "Zur Frage" on the waiting receipt opened its question in "Prüfen". UNVERIFIED in the Tauri window.

## Out of scope

- Reading a document again by its readers: rejected in `knowledge/decision-views.md`.
- Changing a booking of a statement: a statement is the bank's word.
