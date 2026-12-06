# #189 The faults found while the accounts and the parties were read are settled

**Goal:** Every place of the parties, the categories by the model and the bookings by hand where #177 found wrong or doubtful behaviour is either proved right by a test or fixed, so that a failed query is told, "Rückgängig" of a join gives back all the join took, and a refusal says what was wrong.
**Requirements**: FA-30, FA-46, FA-68 · **Depends on**: #177

Found by #177 on 2026-12-06 while the core of statements, accounts and parties was read against `knowledge/decision-clean-code.md`. #177 changes nothing the app does, so every place stayed as it was and is named here. Each was seen in the code. None was run against real data, so each begins with a test that shows whether it is a fault.

## Required

1. **A pass that cannot keep its answer.** `in_the_archive` in `src-tauri/src/categorize.rs` drops the error of the database, and `pass` drops the answer of `keep`. A party whose category cannot be kept stays waiting, `pass` still answers how many it asked, and the loop of `start` runs the next pass at once: the model is asked for the same party again and again without a pause. A failed read ends the pass like a model that did not answer, and nothing is written to the log.
2. **A reply that is no answer.** `ask` in `src-tauri/src/categorize/question.rs` reads a reply that is no JSON, or names no category, as "keine": the party is marked as asked and gets no category. `knowledge/decision-parties.md`, "Rules keep their categories, an error of the model is no answer", wants an unusable reply to leave the party waiting. Whether `ollama` already refuses such a reply before `ask` sees it was not read.
3. **The direction of a party, counted three ways.** `context_of` counts the bookings that count (`replaced_by IS NULL`) and takes an amount of 0 as money in. `rules_over_model`, `ask_again_once` and `ask_other_again_once` in `src-tauri/src/categorize/again.rs` count every booking, also one another booking replaced, and take 0 as neither. A rule that fits one direction only can so answer otherwise at the start than in a pass.
4. **"Rückgängig" of a join gives back a part.** `merge` in `src-tauri/src/parties/joins.rs` moves the spellings, bookings and documents and also the invoices a person paid (`paid_by`), the rules of "Künftig immer" (`move_rules`), "Braucht keinen Beleg" and "ist keine" (`recurring_none`). `undo` gives back the first three only. A correction whose detail cannot be read is marked as taken back though nothing moved.
5. **A name of the owner the app may write over.** `named_by_app` in `src-tauri/src/parties/near.rs` reads a query that fails as "not the owner's name", so `merge_alike`, `name_by_use` and `name_chains` may rename a party the owner named. It is of the kind of #186.
6. **A refusal that says the wrong thing.** `validate`, `Stood::record`, `undo` and `move_to` in `src-tauri/src/hand.rs` refuse a day that is none and a change that cannot be read as `HandError::NotFound`, so the owner reads "Nicht gefunden.".
7. **"Für alle von …" without a party.** `choose_category` in `src-tauri/src/parties/categories.rs`, asked for the whole party of a booking that has none, changes that one booking and says nothing.
8. **A name taken twice.** `taken` in `src-tauri/src/parties/categories.rs` reads one row. When a name is the name of one category and the key of another, only the first is held against the category that is renamed.

## Done when

- [ ] Each of the eight points has a test that shows the behaviour named, written before the fix. A point the test proves right is marked so here with the name of the test, and nothing of it changes.
- [ ] A point the test proves a fault is fixed, and its test fails on the commit before the fix.
- [ ] The check passes: `node scripts/check.mjs`, with its counts in the commit message.

## Out of scope

- The faults of #186, #187 and #188, which #174, #175 and #176 found.
- Faults of the other sections: #178 to #184 each name what they find.
- The rules themselves: #173.
