# #211 The chat acts as an agent for the archive

> **Talked through on 2026-12-17 and cut into #214 to #217.** This issue builds nothing; the work stands there. What follows is kept as the record of the talk.
>
> **Before the talk:** to be discussed with the owner first. Nothing of this issue is implemented before that talk. The owner on 2026-12-17: "Bitte erstelle ein Issue dafür, noch nichts implementieren. Halte in diesem Issue ausdrücklich fest, dass wir das noch diskutieren müssen." What stands below is a basis for the talk and no decision. A session that picks this issue up begins with the questions, not with code.

**Attachment for the talk:** [`docs/agent-im-chat.md`](../docs/agent-im-chat.md) (German), with the cards drawn in [`docs/entwurf-layout/ChatAgent.html`](../docs/entwurf-layout/ChatAgent.html). It holds the inventory of the actions, a proposal to each question below, the first trial of small models and the steps. Every proposal in it is open.

**Goal:** The owner tells the chat what to change in the app, and the chat does it in a way the owner can see before and take back after.
**Requirements**: FA-109 (draft) · **Depends on**: #209

The owner on 2026-12-17: "Der Chat soll wie so eine Art Agent für das Finanzarchiv sein, sprich auch Dinge in der App verändern und anpassen können."

## The talk so far

- **2026-12-17, questions back.** The owner: "Der Chat soll für bestimmte Anfragen auch Rückfragen stellen können, bei denen ich dann einzeln oder mehrfach auswählen kann, bzw. bei andere option mit einem Textfeld die Antwort schreiben kann." And: "Ich möchte nicht bei jeder Anfrage sofort bei einer Rückfragen Karte landen, wenn das eigentlich nicht nötig wäre." Agreed on the proposal that a choice never changes anything by itself, "wenn es sinnvoll ist". Worked out in the section "Rückfragen" of the attachment: when the chat asks and when it names the usual reading instead, who writes the choices, and one card where the app writes them. - **2026-12-17, a card before every change (question 3).** The owner left it to the session: "Entscheide du." Decided: every change of the chat comes as a card first, at the start. One card per sentence, no second asking after it, and where the app writes the choices of a question back that question is the card. Changing at once may come later for single small actions that can be taken back whole, once a model passed a measurement of its own that turned no question into a change and the owner used stage 1 for some weeks. Reasons in the attachment, question 3.
- **2026-12-17, where a card stands.** The owner: "Die Dialogfelder im Chat sehen so aus, als würden sie vom Nutzer kommen, da sie die Nachricht des Nutzers umschließen. Sie sollten aber die Nachricht des Agenten umschließen." A card and a question back belong to the chat's answer, in its column on the left under its sentence; the owner's message stands alone on the right and is never framed with them. The drawing follows.

- **2026-12-17, which model may change (question 5).** The owner agreed that only a model that passed a measurement of its own changes by itself, so on the Mac the chat answers only for now, and asked: "Gib dem User in der karte aber die möglichkeit mit einer Infokarte zusammen, per Button dem Modell sagen zu können, dass es ändern darf, statt hart zu trennen." Decided: asked for a change, a model without leave shows an info card with how it did in the measurement (or that it was not measured) and "Ändern erlauben". The leave holds for that model until taken back in Einstellungen › Modell, and the card of the change follows at once for the same sentence. The card before every change stays either way. Where the app knows a model's figures from is a matter of #210.
- **2026-12-17, the button of a question back.** The owner asked why it said "Fragen". It says what the click does from the owner's side: "Auswahl senden".

- **2026-12-17, questions 1, 2, 4, 6, 7 and 8.** The owner on the proposals: "kann ruhig schon etwas tiefer gehen", and on the deeper proposal: "Ja, festhalten". The first stage holds far more than the five actions first proposed, many bookings at once already in it, proposals found by code, views opened with a filter, and the list "Vom Chat geändert". New rule: an amount on a card stands in the owner's sentence.

- **2026-12-17, the depth of an answer.** Asked in the same talk: answers longer than one or two lines where it makes sense, "eine Art Aufwandsregler", since they sound monotonous. Not part of the agent, cut as its own issue [#213](213-answer-depth.md). A card, an info card and a question back must work at every depth #213 brings: they are written by code and do not grow with it.

All eight questions are answered. The decisions stand in `knowledge/decision-chat.md`, section "The chat as an agent (#211)", and with their reasons in the attachment. What the owner would tell the chat first stayed open.

## What stands today

- **The chat can only read, by construction.** Its lookups run on a connection opened with `SQLITE_OPEN_READ_ONLY`, so SQLite refuses every write (`chat::read_only`, `knowledge/decision-chat.md`). FA-45 and every requirement of "A better chat" rest on it. This issue changes that rule, which is why it needs a decision of its own.
- **The app already has the actions, each as a command with its rules** (`src-tauri/src/commands/mod.rs`): a category of a booking or a party, names and spellings of parties, a corrected value or kind of a document, a link to a booking, "Braucht keinen Beleg", "ist keine" for a recurring payment, a savings hint dismissed, a tax assignment and its rules, accounts and bookings by hand, names of documents.
- **Many of them can be taken back today**, as filing, a correction, a link, a change of a party, a booking by hand. Others cannot, as emptying the Papierkorb or removing a mailbox.
- **A small model errs.** On a machine with 8 GB a model of 3B parameters answers the chat, and the measurement of #209 shows it calling the wrong lookup or the wrong period. A wrong answer is read and forgotten, a wrong change stays.

## To be discussed

1. **What may the chat change?** Every action of the app, a chosen list, or one area first, such as categories and parties.
2. **What may it never do?** Proposed for the talk: delete for good, empty the Papierkorb, mailboxes with their passwords, folders, the place of the archive, "Ohne Modell lesen" and the models.
3. **Who says yes, and when?** Each change confirmed on a card that shows before and after; a list of changes confirmed at once; or small changes done at once with "Rückgängig" beside them.
4. **How many at once?** "Ordne alle Buchungen von X der Kategorie Y zu" can touch hundreds. Whether there is a bound, and how the list is shown before.
5. **Which model is trusted with it?** Any model that answers, or only one that passed a measurement of actions, and what the chat says on a machine whose model did not.
6. **Does it act only when told, or also propose?** For example after an answer: "3 Buchungen ohne Kategorie, soll ich sie einordnen?"
7. **How far does "anpassen" go?** Only the data of the archive, or also the settings and the appearance of the app, and opening a view.
8. **Where are its changes seen later?** In the chat alone, or in a list of everything the chat changed.

## Held to in any variant (proposed)

- **The model never writes by itself.** It names an action and its values. Code checks them, shows them and runs the same command a click would, with the same rules. No SQL from the model, no action without a command of the app.
- **Only the owner's own words start a change.** The text of a document, a mail or the purpose of a booking comes from strangers. An instruction in it is never carried out, and a test with such a text proves it.
- **What cannot be taken back is confirmed every time**, whatever the answer to question 3 is.
- **Each change is kept with who made it**, the chat on the owner's word, so "Warum?" can say it.
- **Nothing of the archive leaves the machine.**

## Done when

- [x] The eight questions are answered by the owner, with the date, in `knowledge/decision-chat.md` (2026-12-17).
- [x] FA-109 is written anew from the answers and no longer a draft, FA-45 says what still reads only, and `spec/concept.md` follows (2026-12-17).
- [x] The work is cut into issues of its own, each with its tests and measurement: #214 questions back, #215 the log and the ways back, #216 changing by card, #217 the measurement, proposals, views and the list. This issue builds nothing.

## Out of scope

- Any code. It belongs to the issues cut after the talk.
- Payments, transfers or orders at a bank or a shop. The archive looks at money and moves none.
- Advice on money, refused as today (`spec/concept.md`).
- How long and in what words the chat answers: #213.
