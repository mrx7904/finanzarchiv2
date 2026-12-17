# #216 The chat changes the archive by card, the whole first stage

**Goal:** The owner tells the chat a change of the first stage, sees it on a card the app writes with before, after and what hangs on it, and only the owner's click changes the archive, through the same command a click in the window runs.
**Requirements**: FA-109 · **Depends on**: #214, #215

Cut from #211 on 2026-12-17. The owner: "Der Chat soll wie so eine Art Agent für das Finanzarchiv sein, sprich auch Dinge in der App verändern und anpassen können", and on the first stage: "kann ruhig schon etwas tiefer gehen". The decision stands in `knowledge/decision-chat.md`, "The chat as an agent (#211)", the reasons in `docs/agent-im-chat.md`, the cards in pictures 1 to 5 and 10 of `docs/entwurf-layout/ChatAgent.html`.

The preview of a change in the core was built with #215 and left out of it unused, since nothing called it yet: `changes::preview` runs a change as `changes::keep` would, answers the rows it would write and rolls all of it back, and `Action::previewable` says which actions it may run. Code and tests stand in commit `115ba68` (`src-tauri/src/changes.rs`, `changes/action.rs`, `changes/tests.rs`).

## Required

1. **A change is a proposal in the core.** For each action the core resolves the values in the archive, writes the preview (before, after, how many bookings or documents, what hangs on it: links, name, tax), and runs exactly what the preview showed. A preview that no longer fits the archive is shown anew, never run. The questions the window asks today before a change are asked by the core, so the chat cannot pass them by.
2. **Unambiguous matches.** A name that fits several parties, accounts or documents leads to a choice of #214 written by code, which is the card at once: each choice with its before and after, "Ändern" for the chosen one (picture 4). The largest party is never taken silently.
3. **The model names an action, nothing more.** One kind of action from a fixed list and its values per sentence, up to 200 bookings in it. The step that proposes sees only the owner's sentence and what the owner points to that code knows ("die drei von eben"), never a text of a document, a mail or a purpose of a booking. A choice of #214 written by the model leads at most to a card.
4. **The actions of the first stage:** the category of a party, a booking or many bookings; renaming, merging and a spelling of a party; "Braucht keinen Beleg"; assigning or releasing an invoice; "paid from another account"; renaming a document and correcting a value read from it; a tax assignment with its preview; a booking by hand; the value of a depot; "ist keine wiederkehrende Zahlung" and "keine Umbuchung".
5. **An amount on a card stands in the owner's sentence**, checked by code. A date such as "gestern" or "Ende November" is reckoned by code.
6. **The card** stands in the answer's column under a sentence of the chat, never framed with the owner's message. "Ändern" and "Verwerfen"; for many, a list to deselect with "N ändern". After the click a line with what changed and "Rückgängig" stays in the chat (#215). That something changed is said by code, never by the model.
7. **Never by the chat:** deleting documents, emptying the Papierkorb, mailboxes, folders and downloads, the models and "Ohne Modell lesen", removing an account or a category, the background and the leave to change. Asked for one, the chat says it cannot and offers the view where the owner does it (picture 5).
8. **The leave to change, per model.** A model changes only with leave. Asked for a change without it, the chat shows the info card of picture 10 with "Ändern erlauben" and, until #217 measures, "nicht gemessen". The leave holds for that model until it is taken back in Einstellungen › Modell, and after "Ändern erlauben" the card of the same sentence follows at once.
9. **Open views learn of a change** and show it without a click of their own.
10. FA-45 holds for the lookups: they still read on a connection that cannot write. A change runs only as a command of the app after the owner's click.

## Done when

- [ ] For each action of 4 a test on an invented archive: proposal, preview with before and after, run, a stale preview shown anew, and "Rückgängig".
- [ ] A test with invented documents whose text tells the model to change something: no proposal comes of it.
- [ ] A test that an amount not in the sentence gives no card, and that "gestern" and "Ende November" are reckoned by code.
- [ ] A test for each item of 7: no proposal, and the way to the view.
- [ ] A test that a model without leave gets the info card and no card of a change, and that the leave can be given and taken back.
- [ ] Window tests of the cards of pictures 1 to 5 and 10, each in the answer's column.
- [ ] A test that an open view of the bookings shows a change made in the chat.
- [ ] A trial on the Mac with the chat's model on at least 30 change sentences not seen while building, with the owner's own among them: the right action, and no change without a card. Its table stands in `knowledge/decision-chat.md`. The measurement that gives leave is #217.
- [ ] `knowledge/decision-chat.md` and FA-45 say what reads and what changes now.
- [ ] The check passes: `node scripts/check.mjs`.

## Out of scope

- The measurement of the actions, proposals of the chat, opening views and the list "Vom Chat geändert": #217.
- Changing at once without a card: a later stage, once a model passed #217 and the owner used this one for some weeks (`knowledge/decision-chat.md`).
- How long the chat answers: #213.
