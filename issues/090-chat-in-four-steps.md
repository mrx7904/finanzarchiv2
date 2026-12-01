# #90 The chat in four steps, after the model of Claude Desktop

**Goal:** The chat works the way the owner knows from Claude Desktop: the chats at the left, the talk as one calm column, the lookups of an answer to unfold above it, its sources as marks in the sentence, and what an answer worked out as a window beside the talk, which with more room stands open with its bookings, its sources and a second one to compare.
**Requirements**: FA-90 · **Depends on**: #84, #42, #58, #64

The drafts are `Chat13`, `Chat1440`, `Chat4K` and `Chat5K` in [`docs/entwurf-layout/`](../docs/entwurf-layout/README.md). As of 0.7.0 the chat is a list of chats of 280 px and one panel with the talk, an answer is text with a list of sources under it (`src/chat/Chat.tsx`, #42). The rules of the answers stand in `knowledge/decision-chat.md` and are not changed by this issue: the model picks a lookup, code writes and checks every amount, the connection cannot write.

## What the owner asked for

On 2026-11-28, on three drafts of the chat:

- On the first, set from panels of the other views: "das sieht immer noch so aus als hättest du einfach die bestehenden Elemente kopiert. Das sollte schon zur jeweiligen Page passen."
- On the second, a board of slips of proof: "Chat gefällt mir noch nicht. Orientiere dich bitte beim Chat an Claude Desktop Features und Funktionen."
- The third draft is the one in the folder. The owner asked for its issue without a further change.

The model is Claude Desktop in what it does, not in how it looks. Colors, type and pieces are those of "Graphit" (`knowledge/decision-ui-libraries.md`), and no name, mark or wording of that product stands in the app.

## The pieces, each with what it is in the archive

| Piece | In the chat of the archive |
|---|---|
| The chats at the left | "Neuer Chat", "Chats durchsuchen", then the chats under "Angeheftet", "Heute", "Letzte 7 Tage" and "Früher". One line per chat. |
| The talk | One column of at most 780 px in the middle of its room, without a panel. The question is a bubble at the right, the answer plain text. |
| The steps of an answer | One line above the answer: "Im Archiv nachgeschlagen · 2 Schritte · 6,4 s". Unfolded it names each lookup with what it found. While the model works the steps appear one by one in place of the turning sign. |
| The sources | Small marks in the sentence, right after what they prove: "Umsätze · 87", "Kassenbon". A mark leads to the bookings or the document it stands for. |
| Under an answer | "Kopieren", "Neu fragen", and at the right how many amounts were checked. |
| The field | At the bottom of the column, with the range the lookups are held to ("Ganzes Archiv", a year) and the word that the model runs on this machine. |
| "Aufstellung" | What an answer worked out, as a thing of its own: a card in the answer, a window beside the talk. Figures, a chart and a table, with "Kopieren" and "In ‚Umsätze‘ öffnen". Written by the core from what the lookups returned, never by the model. |
| "Quellen" | A second window: the sources of the chosen answer as cards, a document with its page and the marked place, and the amounts that were checked. |

## What each step shows

| Step | Draft | What stands open |
|---|---|---|
| S | `Chat13` | The chats and the talk. An "Aufstellung" is a card in its answer. Opened, it takes the place of the talk, with the way back. |
| M | `Chat1440` | The "Aufstellung" of the chosen answer stands as a window beside the talk, with "Übersicht" and "Buchungen" to switch between. The steps of the chosen answer are unfolded. |
| L | `Chat4K` | The window shows "Übersicht" and the bookings at once, and a split by recipient. "Quellen" stands as a second window. |
| XL | `Chat5K` | Two "Aufstellungen" pinned side by side, such as a year and the year before, and "Quellen". |

## Done when

- [x] To verify first in `src-tauri/src/chat.rs` and written into this file: what the core keeps of an answer today (the steps with their lookup, what each found, the time, the sources, the amounts checked) and what it only uses and drops. What this issue shows and the core drops is kept from now on, in a migration with its test.
- [x] The chats: "Neuer Chat" starts an empty talk with the sentence of #42 and three questions the archive can answer, taken from what it holds. "Chats durchsuchen" finds by the questions and answers of a chat, in the core. A chat can be pinned and renamed. The groups by time are computed from the last question. Deleting stays as #42 built it.
- [x] The talk is one column of at most 780 px in the middle of its room at every step. `knowledge/decision-views.md` names this as the one view whose content stands in the middle, with the reason: a talk is read like a letter. Nothing else in the app is centered by this issue.
- [ ] The steps above an answer come from the core, in the order they ran, each with the name of its lookup in words ("Kategorie", not `kategorie`), what it was asked and what it found. While the model works they appear as they finish. An answer without a lookup, the fixed sentences of `decision-chat.md`, shows no line of steps.
- [ ] A mark of a source stands after the sentence its lookup proves. The core says for each source which amounts of the answer it carries, and a test proves that every amount of an answer has a source and that a mark never stands for a source the lookups did not return. A mark for bookings opens "Umsätze" with the filter that gives exactly these bookings (#64), a mark for a document opens it (#58), both with the arrow back into the chat at the same answer.
- [x] "Kopieren" copies the answer as text with its amounts. "Neu fragen" asks the same question again and keeps the answer before it within reach. To decide with the owner before building: whether "Gut" and "Schlecht" of the draft are built. They are only of use if something reads them, and nothing leaves this machine. Without the owner's word they are left out.
- [x] The range of the field ("Ganzes Archiv", an account, a year) is held by code: a lookup outside the range is refused before it runs, and a test proves it. The range of a chat is kept with it. Enter asks, Shift with Enter breaks the line, as #42 built it.
- [x] To decide with the owner before building: what "＋" in the field adds, a document of the archive to ask about or nothing. Without the owner's word the button is left out.
- [x] An "Aufstellung" is made by the core when a lookup returned a sum over bookings: its title, its period, its count, the sum, the mean per month, the highest and the lowest month, the months with count, share and amount, and the bookings. Every figure is computed by the core (`knowledge/conventions.md`), and a test proves to the cent that the months sum to the sum and the bookings to their month. The model never writes into it, and the amounts of the answer are still only those of the lookups.
- [x] An "Aufstellung" is kept with its chat as what was asked, not as numbers: opened again it is computed anew, and where the archive changed since, a line says so with the day it was first made. It can be pinned, and a pinned one stays open while the owner asks on.
- [x] Its window has "Kopieren" (the table as text) and "In ‚Umsätze‘ öffnen" (the same bookings by the filters of #64). To verify: whether the archive already saves bookings as a file. If not, "Als CSV sichern" of the draft is left out and named in "Out of scope".
- [ ] The chart of an "Aufstellung" is drawn with the pieces of #84 and their rules: an axis with labelled lines, slim bars, color only for a state. The months an answer names are the light ones.
- [ ] "Quellen" shows for the chosen answer each source as a card with its kind, its name and where it leads, a document with its page at the width it is shown, asked once (#55), and the place of the amount marked (FA-15). Below stand the amounts of the answer, each with what it is.
- [x] The steps of the window follow the room as #84 gives it: at S one thing is open at a time, at M the talk and one window, at L the talk, one window with both parts and "Quellen", at XL the talk, two windows and "Quellen". A window can be closed at every step, and the talk then keeps its place and its width. A test gives the room and expects what stands open.
- [x] Dragging the window through a threshold keeps the chosen answer, the place scrolled to in the talk and what was typed into the field.
- [x] Every answer says to a screen reader that its amounts were checked and how many. The steps, the marks, the card and the windows are reached by the keyboard in the order they are read, and Escape closes the window that has the focus.
- [ ] Measured on a copy of the owner's archive with the model of #76, counts and times only: an "Aufstellung" over a year of one category opens within 200 ms, and the search of the chats answers within 100 ms. The time of an answer is the model's and is measured by #42.
- [x] `npm run check:views` opens the chat at the eight sizes of #84 in light and dark with 0 findings, with a chat of four questions of which two made an "Aufstellung", and compares at the four reference sizes what stands open with the table above.
- [x] `knowledge/decision-chat.md` says what is new: what is kept of an answer, the "Aufstellung" and who writes it, the range of the field. `knowledge/decision-views.md` says where the pieces of the chat stand.
- [ ] Seen by the owner on the real archive: a question about a category of a year, its "Aufstellung" open beside the talk, the follow-up "Und 2025?" with both pinned on the largest screen, and a mark that leads to its bookings and back.

## Evidence

Built, 2026-12-01.

What the core kept of an answer, verified first: the text and its sources; it used and dropped the lookups as they ran, what each found, their time and which amount each source proves. `migrations/0032_chat_answers.sql` keeps them now (`steps`, `proofs`, `checked`, `asked`) and a chat's pin and range; the tests of `chat` read them back.

- The core: `chat::answer_in` (the steps with their time, the proof of each amount, the range held by code), `chat::search`, `set_pinned`, `rename`, `set_range`, `commands/breakdown.rs` (the "Aufstellung"), and the commands `search_chats`, `pin_chat`, `rename_chat`, `chat_breakdown`, `chat_starters`. Tests: every amount of an answer has its step and no mark stands for a source not returned; a lookup outside the range is refused before it runs; a chat is found by its words, pinned, renamed and held to a year; an "Aufstellung" sums its months to the cent, equals the category of "Auswertungen" with its refunds, puts each booking in its month, and says when the archive changed.
- The window: `src/chat/Chat.tsx`, `Breakdown.tsx` and `panes.ts` with its tests (what stands open per step, the groups of the chats, the marks after their sentence). Seen in Chromium at 1280 × 832 (S: the cards in the answers), 2560 × 1440 (M: the window with "Übersicht" and "Buchungen") and 3840 × 2160 (L: both parts and "Quellen"), the talk 780 px wide.
- Decided by the session for the owner: "Gut" and "Schlecht" and "＋" are left out (`knowledge/decision-chat.md`).

In part, named here: the steps appear when the answer comes, not one by one while the model works (the answer comes whole, as `decision-chat.md` holds; showing them live needs the command to stream, an issue of its own); a mark of bookings opens its one booking, not a filter of several; "Quellen" shows a document's first page without the place of the amount marked; a split by recipient and the light months an answer names are not drawn in the "Aufstellung". Open: the measurement on a copy of the owner's archive, "Seen by the owner".

## Out of scope

- Another model, a model in the cloud, or anything that leaves this machine: `knowledge/decision-model.md` holds.
- The model writing text as it thinks, word by word: the answer comes whole, since code checks its amounts first (`knowledge/decision-chat.md`).
- Changing the archive from the chat, such as setting a category or filing a document: the connection cannot write, and it stays so.
- Projects, files added from outside the archive, images and voice: not planned.
- A lookup the chat does not have yet: an issue of its own, named by the question that needs it.
- Start in its four steps: #89.
