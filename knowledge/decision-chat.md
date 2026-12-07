# Decision: the chat looks up through fixed lookups on a read-only connection, code checks its numbers

**Decided:** 2026-11-27 (#42, FA-45), taken over from 1.0 (`decision-chat.md` there) · applies to `src-tauri/src/chat.rs`, `src-tauri/src/commands/chat.rs`, the tables `chats` and `chat_messages` (migration 0026)

## Decision

- **Ten fixed lookups** that reuse the core's own reads, never SQL from the model: `einnahmen_ausgaben` (#33), `kategorie` and `partei` (#33, #43), `buchungen`, `dokumente` (name and the text of the pages), `gehalt` (#35), `regelmaessig` (#34), `steuern` (#41), `kontostand` (#36), `offene_rechnungen` (#63, the invoices open and overdue as `invoices::payments` decides). An unknown category returns the known ones, so the model can ask again.
- **A read-only connection.** The lookups run on the archive file opened with `SQLITE_OPEN_READ_ONLY` (`chat::read_only`): SQLite refuses every write, whatever a lookup does. The archive is locked only to read the history and to keep the question and the answer, never while the model works.
- **The model picks, code decides.** Each round the model answers in a JSON schema: a lookup with its tool, year, month and words, or the answer. At most four lookups, then the schema allows only the answer. This uses the one `LocalModel::ask` of the readers, so the chat goes through the same client and its limits.
- **Code writes and checks the numbers.** Every amount of a lookup is formatted by code ("1.234,56 €"). Every amount of the answer must be one of them, compared without sign. A miscopied amount gets one round of correction, a second one replaces the answer by "Die Zahlen dazu kann ich nicht sicher wiedergeben. Die Quellen stehen unten." An amount without any lookup gets one reminder to look up, then the same sentence.
- **Nothing found is a fixed sentence.** When every lookup found nothing, the answer is "Dazu habe ich im Archiv nichts gefunden.", whatever the model wrote.
- **The sources are what the lookups returned**, the documents and bookings, never what the model names.
- **Taxes carry the notice.** An answer that used `steuern` ends with `taxes::CHECK_NOTICE` by code.
- **The history in chats.** The last six turns go with a question, so "Und 2025?" works. A chat is titled by its first question and deleted whole with its messages.
- **To the window:** `list_chats`, `chat_messages`, `ask_chat` (async, the model on a worker thread), `delete_chat`. The view "Chat" is built with the frame (#44, #45), after `decision-views.md`.

- **The steps while the model works (#90, 2026-12-01).** The answer still comes whole, checked before it is kept. Each lookup is told to the window as it finishes (`chat::answer_watched`, the event `ChatStepDone`), so the steps stand under the question while the model works; they are the same steps the answer keeps, in their order (`chat::tests::each_lookup_is_told_as_it_finishes_in_the_order_it_ran`).
- **The marks (#90, 2026-12-01).** The bookings a sentence names are one mark that opens "Umsätze" with exactly these bookings; a single booking opens itself, a document opens itself (`src/chat/panes.ts`, `groupMarks`). In "Quellen" a document shows the page of the amount the answer took from it, marked where the archive stored its place.

## Measured on 2026-11-27

`chat::tests` with a model that plays given steps: the read-only connection refuses a write, an answer that copies its amount with its booking as source, one correction and then the sentence without numbers, the fixed sentence when nothing was found, a number without a lookup refused, four lookups at most, the tax notice and the history in the prompt, an unknown category, chats kept and deleted whole, the check without sign.

`examples/measure/` with `--reader chat --archive <copy>` asks ten questions whose right amount the core computes on the same copy (income and spending of a year and a month, three categories, the balance of all accounts, two with nothing to find), and counts the answers that name it, with the time per answer. **Not run yet:** Ollama was not running on 2026-11-27 and is not started on the side.

**Open:** that measurement with the owner's archive copy, and the view.

# The chat in four steps (#90)

**Decided:** 2026-12-01 · applies to `src-tauri/src/chat.rs`, `migrations/0032_chat_answers.sql`, `src-tauri/src/commands/breakdown.rs` and `src/chat/`. The rules above hold unchanged: the model picks a lookup, code writes and checks every amount, the connection cannot write.

- **What an answer keeps,** verified first: before #90 the core kept the text and the sources and dropped the lookups as they ran, what each found, its time and which amount a source proves. Now `chat_messages` keeps `steps` (each lookup in words, what it was asked, what it found in one line, its milliseconds), `proofs` (each amount of the answer with the step that returned it and that step's sources), `checked` (how many amounts were checked) and `asked` (the lookups over bookings, for their "Aufstellung"). Older answers keep empty lists.
- **A mark of a source** stands after the sentence whose amount it proves (`sentencesWithMarks`), a source no sentence names after the last one. `chat::tests` proves that every amount of an answer has its step and that a mark never stands for a source the lookups did not return.
- **The range of the field** ("Ganzes Archiv" or a year) is held by code: a lookup of another year is refused before it runs and says so to the model and in its step. A chat keeps its range (`chats.range_year`).
- **The chats** can be pinned and renamed, are searched in the core by every word of their title, questions and answers, and are grouped by their last question. An empty chat offers three questions taken from what the archive holds (`chat_starters`).
- **The "Aufstellung"** (`commands/breakdown.rs`) is made by the core from what a lookup over bookings ("Kategorie", "Partner", "Buchungen") asked, each time it is opened, never by the model and never stored as numbers: its title, period, count, sum, the mean per month, the highest and lowest month, each month with count, share and amount, and the bookings. It counts as "Auswertungen" does, a refund lowering its category, and a test proves its sum equals the category of "Auswertungen" and its months and bookings to the cent. Its day and sum when first made are kept, so it says when the archive changed since. It opens the same bookings in "Umsätze" and saves them as a table (#69).
- **Left out on the session's decision** (the owner left the night's decisions to it): "Gut" and "Schlecht" under an answer, since nothing would read them and nothing leaves this machine; "＋" in the field, since asking about one document is no lookup the chat has.


## The chat checks every amount and shows its own chat (#134, 2026-12-02)

Found in the bug hunt of the night:
- The check of amounts caught only "1.234,56 €": "rund 1.200 €", "1.234,56 EUR", "€ 1.234,56" and "12,50" passed unchecked. Every amount-like number of an answer, with cents or with a sign of the currency on either side, is now held against what the lookups returned; a year or a count is no amount.
- A chat held to a year asked lookups without a year in the running year and refused them as outside its range. A missing year is now the chat's year, and the tools without a year are never outside it.
- The "Aufstellung" of a lookup "buchungen" took other bookings than the answer: another year, the whole query as one text, sums with moves. Both now come from one search (`chat::booking_hits`): every word in party or purpose, in every year when none was asked (`Asked.year` is then none), and the answer's sum leaves moves out as the "Aufstellung" does.
- Switching chats while an answer was pending wrote the old chat's talk under the new one; the pending question and its answer stay in their own chat. Choosing or deleting a chat closes what stood beside it, and each "Aufstellung" is a window of its own, so none keeps the rows of the one before.

## The faults #178 found, settled (#190, 2026-12-07)

- **An amount is read whole.** The check of an answer reads the euros of an amount with their points or without and compares it as `Cents` writes it, so "1234,56 €" is checked as 1.234,56 €, never as its tail 234,56 € (`chat::amounts`).
- **A failed lookup is a fault of the archive.** A lookup the archive cannot run ends the answer with `ChatError::Archive`, which the command logs and answers as a fault of the app, no longer as a bad answer of the model.
- **The notice after taxes, always.** Every answer after a lookup that touched taxes carries `taxes::CHECK_NOTICE`, also the answer without sure numbers and the one for a model that wrote no text. That one is `NO_TEXT` ("Darauf konnte ich keine Antwort schreiben. Frag gern noch einmal anders."), a sentence about no text, not about numbers. Its words were chosen on the owner's behalf.
- **The year a lookup searched in.** Bookings of a month the model named without a year are searched in the running year and kept with it, so the "Aufstellung" made anew in another year shows the same month. The line of steps names the year a lookup searched in and none for a lookup without one, or for bookings searched in every year (`Tool::year_searched`). An "Aufstellung" kept before with a month and no year still takes the running year.
- **Kept whole.** An answer is kept with what proves it in one row, a chat is deleted with its messages in one transaction.

## A talk that could not be loaded (#194, 2026-12-07)

The window keeps a talk with the chat it was loaded for (`messagesOf` of `src/chat/useChat.ts`), so the talk of the chat chosen before never stands under another. While a talk loads nothing stands, and one that could not be loaded is said where it would stand, with "Erneut versuchen" and without the questions of an empty chat. The failure of a chat goes when another is chosen.
